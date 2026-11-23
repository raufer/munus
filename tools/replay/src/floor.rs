// SPDX-License-Identifier: Apache-2.0
//! The floor under the replay: a file that names the vectors that pass, one name a line, from
//! which a name leaves only with its vector. A run given the file holds every vector it replayed
//! to it: a vector the file names that is now out of scope is a finding, so that a kernel cannot
//! pass by answering not built; a vector that passes and that the file does not name is a
//! finding too, so that the file is always what passes; and so is a name of no vector of the
//! run, so that a name left by a vector renamed or retired, or a mistyped one, never stays. A
//! vector the file names that fails already has its own finding, and gets no second. The file is
//! written by the replayer itself ([`written`]): each name it held of a vector of the run,
//! whatever that vector's result, with every vector that passed. That a name leaves only with
//! its vector is held against the change's base, by the stage `replay` of `cargo xtask verify`.
//!
//! A line that opens with `#`, or holds nothing, is no name.

use std::collections::BTreeSet;

use crate::replay::Replayed;
use crate::report::{self, LINT, Replay, Vector};

/// What the file says above its names, as [`written`] writes it.
pub const HEADER: &str = "# SPDX-License-Identifier: Apache-2.0
# The vectors of `vectors/` that pass against the kernel's driver, one name a line, in the order
# of their names. `cargo run -q -p replay -- --write spec/passed.txt spec/vectors` writes it, and a
# name leaves only with its vector. `cargo xtask verify` holds every vector it names to pass.
";

/// Each name the file's `text` holds, with its line, counted from 1.
#[must_use]
pub fn names(text: &str) -> Vec<(usize, String)> {
    text.lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line.trim()))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
        .map(|(line, name)| (line, name.to_owned()))
        .collect()
}

/// The findings of a run of `vectors` against the file at `path`, which holds `text`; `replayed`
/// is how the vectors were given on the command line, for the fix.
#[must_use]
pub fn findings(path: &str, text: &str, vectors: &[Vector], replayed: &str) -> Vec<String> {
    let named = names(text);
    let mut found = Vec::new();
    for vector in vectors {
        let line = named
            .iter()
            .find(|(_, name)| *name == vector.name)
            .map(|(line, _)| *line);
        match &vector.result {
            Replay::Replayed(Replayed::OutOfScope { at, not_built, .. }) => {
                if let Some(line) = line {
                    found.push(format!(
                        "[{LINT}] {path}:{line}: The vector `{}` passed, and is now out of scope at {at}, where `{not_built}` is not built. — fix: Mend the kernel so that the vector passes again; a vector that passed stays passed.",
                        vector.name
                    ));
                }
            }
            Replay::Replayed(Replayed::Passed { .. }) => {
                if line.is_none() {
                    found.push(format!(
                        "[{LINT}] {path}:1: The vector `{}` passes, and the file does not name it. — fix: Run `cargo run -q -p replay -- --write {path} {replayed}`, and commit what it writes.",
                        vector.name
                    ));
                }
            }
            // A vector that fails has a finding of its own, named or not.
            Replay::Replayed(Replayed::Failed { .. }) | Replay::Refused(_) => {}
        }
    }
    let run = of_the_run(vectors);
    found.extend(
        named
            .iter()
            .filter(|(_, name)| !run.contains(name.as_str()))
            .map(|(line, name)| format!(
                "[{LINT}] {path}:{line}: The file names `{name}`, and no vector of `{replayed}` is named so. — fix: Run `cargo run -q -p replay -- --write {path} {replayed}`, which drops each name of no vector, and commit what it writes."
            )),
    );
    found
}

/// Whether a run of `vectors` that gave `breaches` of the file has failed: a vector failed, or
/// the file was breached.
#[must_use]
pub fn failed(vectors: &[Vector], breaches: &[String]) -> bool {
    report::failed(vectors) || !breaches.is_empty()
}

/// The file's text once a run of `vectors` is written into the file that held `text`: the
/// header, then each name it held of a vector of the run, whatever that vector's result, and
/// every vector that passed, once each, in the order of their names. A name of no vector of the
/// run is dropped.
#[must_use]
pub fn written(text: &str, vectors: &[Vector]) -> String {
    let run = of_the_run(vectors);
    let all: BTreeSet<String> = names(text)
        .into_iter()
        .map(|(_, name)| name)
        .filter(|name| run.contains(name.as_str()))
        .chain(
            vectors
                .iter()
                .filter(|vector| vector.word() == "passed")
                .map(|vector| vector.name.clone()),
        )
        .collect();
    let mut out = HEADER.to_owned();
    for name in all {
        out.push_str(&name);
        out.push('\n');
    }
    out
}

/// The name of each vector of a run, whatever its result.
fn of_the_run(vectors: &[Vector]) -> BTreeSet<&str> {
    vectors.iter().map(|vector| vector.name.as_str()).collect()
}
