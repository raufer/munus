// SPDX-License-Identifier: Apache-2.0
//! What a run says. A vector is passed, failed or out of scope; a run fails only if a vector
//! failed, and a vector refused for its form has failed. In text, each failed vector is one
//! finding in the repository's form, `[replay] path:line: what — fix: how`, on standard output,
//! and the summary is notes: `N vectors, S steps: P passed, F failed, O out of scope` (S counts
//! the steps of the vectors that passed), then one line for each input or read not built, with
//! its count of vectors, the most first. As JSON, it is one line: a list with each vector's
//! `result`, `passed`, `failed` or `out of scope`, with `where` and `not_built` for the last
//! and `why` for a failure. The words are the kit's own replayer's, so the two can be set side
//! by side.

use serde_json::{Map, Value, json};

use crate::driver::Driver;
use crate::form::{self, Refused};
use crate::replay::{self, Replayed};

/// The id of a finding of this tool: its name.
pub const LINT: &str = "replay";

/// What became of one vector file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Replay {
    /// It was replayed.
    Replayed(Replayed),
    /// A line of it is not in the form, so it was not replayed.
    Refused(Refused),
}

/// One vector's result, with its file and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vector {
    /// The file, as it was given.
    pub path: String,
    /// The vector's name: its head's, or its file's.
    pub name: String,
    /// What became of it.
    pub result: Replay,
}

impl Vector {
    /// The kit's word for its result.
    #[must_use]
    pub const fn word(&self) -> &'static str {
        match &self.result {
            Replay::Replayed(Replayed::Passed { .. }) => "passed",
            Replay::Replayed(Replayed::Failed { .. }) | Replay::Refused(_) => "failed",
            Replay::Replayed(Replayed::OutOfScope { .. }) => "out of scope",
        }
    }

    /// Its finding, in the repository's form, where it failed.
    #[must_use]
    pub fn finding(&self) -> Option<String> {
        let (line, what, fix) = match &self.result {
            Replay::Replayed(Replayed::Failed { line, mismatch }) => (
                *line,
                format!("The vector `{}` failed at {}: {}.", self.name, mismatch.at, mismatch.why),
                format!(
                    "Replay it alone with `cargo run -q -p replay -- {}`, and mend what gave the observation, never the vector, which is what the model observed.",
                    self.path
                ),
            ),
            Replay::Refused(refused) => (
                refused.line,
                format!("The vector `{}` is not in the form, so it was not replayed. {}", self.name, refused.what),
                "Record the vector again from the model, in the form that `tools/replay/schemas/line.v1.json` gives, rather than edit it by hand.".to_owned(),
            ),
            Replay::Replayed(Replayed::Passed { .. } | Replayed::OutOfScope { .. }) => return None,
        };
        Some(format!(
            "[{LINT}] {}:{line}: {what} — fix: {fix}",
            self.path
        ))
    }

    /// Its result as the kit's replayer gives it in JSON.
    #[must_use]
    pub fn json(&self) -> Value {
        let mut out = Map::new();
        out.insert("vector".to_owned(), json!(self.name));
        out.insert("path".to_owned(), json!(self.path));
        out.insert("result".to_owned(), json!(self.word()));
        match &self.result {
            Replay::Replayed(Replayed::Failed { mismatch, .. }) => {
                out.insert(
                    "why".to_owned(),
                    json!(format!("{}: {}", mismatch.at, mismatch.why)),
                );
            }
            Replay::Refused(refused) => {
                out.insert(
                    "why".to_owned(),
                    json!(format!("line {}: {}", refused.line, refused.what)),
                );
            }
            Replay::Replayed(Replayed::OutOfScope { at, not_built, .. }) => {
                out.insert("where".to_owned(), json!(at));
                out.insert("not_built".to_owned(), json!(not_built));
            }
            Replay::Replayed(Replayed::Passed { .. }) => {}
        }
        out.insert("passed".to_owned(), json!(self.word() == "passed"));
        Value::Object(out)
    }
}

/// The summary of a run, as notes: the counts, then each input or read not built with its
/// count of vectors, the most first, and in the order first met where two are as many.
#[must_use]
pub fn summary(vectors: &[Vector]) -> Vec<String> {
    let count = |word: &str| {
        vectors
            .iter()
            .filter(|vector| vector.word() == word)
            .count()
    };
    let steps: usize = vectors
        .iter()
        .map(|vector| match &vector.result {
            Replay::Replayed(Replayed::Passed { steps }) => *steps,
            Replay::Replayed(Replayed::Failed { .. } | Replayed::OutOfScope { .. })
            | Replay::Refused(_) => 0,
        })
        .sum();
    let mut lines = vec![format!(
        "{} vectors, {steps} steps: {} passed, {} failed, {} out of scope",
        vectors.len(),
        count("passed"),
        count("failed"),
        count("out of scope")
    )];
    let mut scope: Vec<(&str, usize)> = Vec::new();
    for vector in vectors {
        if let Replay::Replayed(Replayed::OutOfScope { not_built, .. }) = &vector.result {
            match scope
                .iter_mut()
                .find(|(what, _)| *what == not_built.as_str())
            {
                Some((_, count)) => *count += 1,
                None => scope.push((not_built, 1)),
            }
        }
    }
    scope.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    lines.extend(scope.into_iter().map(|(what, count)| {
        format!("out of scope: {count} vectors at the first input or read not built: {what}")
    }));
    lines
}

/// Whether the run failed: some vector failed.
#[must_use]
pub fn failed(vectors: &[Vector]) -> bool {
    vectors.iter().any(|vector| vector.word() == "failed")
}

/// Reads the vector in `text`, from the file `path`, and replays it through `driver`. A vector
/// whose head names it otherwise than its file does is refused at its first line, so that a
/// vector has one name: the floor reads its head's, and the stage `replay` of `cargo xtask
/// verify` its file's.
pub fn file<D: Driver>(driver: &mut D, path: &str, text: &str) -> Vector {
    let stem = path
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .trim_end_matches(".jsonl")
        .to_owned();
    match form::read(text).and_then(|vector| named(vector, &stem)) {
        Ok(vector) => Vector {
            path: path.to_owned(),
            name: vector.head.vector.clone(),
            result: Replay::Replayed(replay::vector(driver, &vector)),
        },
        Err(refused) => Vector {
            path: path.to_owned(),
            name: stem,
            result: Replay::Refused(refused),
        },
    }
}

/// Returns `vector` where its head names it as its file does, `stem`; else what refuses it, at
/// the file's first line.
fn named(vector: form::Vector, stem: &str) -> Result<form::Vector, Refused> {
    if vector.head.vector == stem {
        return Ok(vector);
    }
    Err(Refused {
        line: 1,
        what: format!(
            "Its head names it `{}`, and its file `{stem}.jsonl`; a vector's head names it as its file does.",
            vector.head.vector
        ),
    })
}
