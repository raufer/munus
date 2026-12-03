// SPDX-License-Identifier: Apache-2.0
//! The conformance kit: every vector under `spec/vectors/`, replayed against
//! the kernel's driver by the tool `replay`, as `cargo run -p replay` starts
//! it in the build that the tests made, held to the floor under it,
//! `spec/passed.txt`: the vectors that pass, from which a pass leaves only
//! when no vector holds its steps and a commit says why, or when its name
//! stays held to steps recorded again in place. `cargo run` starts without
//! `--locked`, as every command whose words hold `--` does
//! (`stage::tool::cargo`). The early assertion covers it: `verify` asserted
//! the lockfile before any stage started (`doctor::lockfile`), so it meets a
//! fitting one and writes nothing.
//!
//! The replayer prints each vector that failed as a finding in the
//! repository's form, `[replay] path:line: what — fix: how`, and each breach
//! of the floor the same way: a vector the floor names that is now out of
//! scope, a vector that passes and that the floor does not name, and a name
//! of no vector. A vector out of scope that the floor does not name is no
//! finding. The stage reads those lines back, and its note gives the
//! replayer's counts of what passed, failed and was out of scope.
//!
//! Against the change's base, the stage holds the floor itself, by each
//! vector's steps and not its file's name ([`judged`]): a pass never moves to
//! a name the floor does not hold, and one that ends is a finding unless the
//! name stays held to its steps recorded again in place, or a `Test-Change`
//! trailer names its test. Its note says where the steps of each name that
//! left went, and which names are held to steps recorded again in place. It
//! reads more than the floor only when it judges a name: the kit now, and the
//! vectors the change modifies or deletes at the base, in a few programs
//! ([`branch::at_base_together`]).
//!
//! It runs for a change to the vectors, to the floor, to the replayer, to the
//! kernel whose driver it is, or to the workspace's build.

pub mod judged;
pub mod steps;

use std::collections::{BTreeMap, BTreeSet};

use crate::affected::WORKSPACE_FILES;
use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome};
use crate::known::branch;
use crate::stage::tool::{CARGO_INSTALL, Tool, cargo};
use crate::stage::{Decision, Kind, Stage};
use crate::system::System;

/// The id of a vector that failed, the replayer's own.
pub const LINT: Staged = Staged::Replay;

/// The folder of the kit's vectors, from the root.
pub const VECTORS: &str = "spec/vectors";

/// The floor: the file of the vectors that pass, from the root.
pub const PASSED: &str = "spec/passed.txt";

/// The paths from the root whose change concerns the stage, beside the
/// workspace's build: the vectors, the floor, the replayer and the kernel.
pub const WATCHES: [&str; 4] = [
    "spec/vectors/",
    PASSED,
    "tools/replay/",
    "crates/contexts/plane/domain/kernel/",
];

/// The kit's vectors, replayed against the kernel.
#[derive(Clone, Copy, Debug)]
pub struct Replay;

impl Stage for Replay {
    fn name(&self) -> &'static str {
        "replay"
    }

    fn kind(&self) -> Kind {
        Kind::Test
    }

    fn decide(&self, context: &Context) -> Decision {
        if WATCHES
            .iter()
            .chain(WORKSPACE_FILES.iter())
            .any(|watched| context.change.touches(watched))
        {
            Decision::Run
        } else {
            Decision::Skip(context.change.untouched(
                "no vector under `spec/vectors/`, not `spec/passed.txt`, nothing of `replay` or the kernel, and not the workspace's build",
            ))
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let invocation = cargo(
            context,
            &[
                "run", "--quiet", "-p", "replay", "--", "--passed", PASSED, VECTORS,
            ],
        );
        let tool = Tool::new("replay", CARGO_INSTALL);
        let output = match tool.launch(system, &invocation) {
            Ok(output) => output,
            Err(failed) => return failed,
        };
        let findings: Vec<Finding> = output.stdout.lines().filter_map(finding).collect();
        let mut outcome = tool.judge(&invocation, &output, findings);
        let (base, notes) = against_the_base(context, system);
        outcome.absorb(base);
        let left = if notes.is_empty() {
            String::new()
        } else {
            format!(" {}", notes.join(" "))
        };
        match counts(&output.stderr) {
            Some(counts) => outcome.noted(format!(
                "It replayed {counts}, against the kernel's driver; a vector out of scope is no finding unless `{PASSED}` names it.{left}"
            )),
            None if !left.is_empty() => outcome.noted(left.trim_start().to_owned()),
            None => outcome,
        }
    }

    fn detail(&self, _context: &Context) -> Option<String> {
        Some(format!(
            "It replayed every vector of `{VECTORS}/` against the kernel's driver; a vector out of scope is no finding unless `{PASSED}` names it."
        ))
    }
}

/// Returns the finding that one line of the replayer's report gives, or
/// `None` for a line that is not one: `[replay] <path>:<line>: <what> — fix:
/// <how>`.
#[must_use]
pub fn finding(line: &str) -> Option<Finding> {
    let rest = line.strip_prefix(&format!("[{}] ", LINT.id()))?;
    let (place, said) = rest.split_once(": ")?;
    let (path, number) = place.rsplit_once(':')?;
    let (what, fix) = said.split_once(" — fix: ")?;
    Some(Finding::new(LINT, path, number.parse().ok()?, what, fix))
}

/// Returns the counts of the replayer's summary, read from its standard
/// error, as a phrase: `2160 vectors: 0 passed, 0 failed and 2160 out of
/// scope`; `None` where it printed none.
#[must_use]
pub fn counts(stderr: &str) -> Option<String> {
    stderr.lines().find_map(|line| {
        let summary = line.strip_prefix("note: ")?;
        let (vectors, rest) = summary.split_once(" vectors, ")?;
        let (_, results) = rest.split_once(" steps: ")?;
        let mut parts = results.split(", ");
        let passed = parts.next()?.strip_suffix(" passed")?;
        let failed = parts.next()?.strip_suffix(" failed")?;
        let out = parts.next()?.strip_suffix(" out of scope")?;
        Some(format!(
            "{vectors} vectors: {passed} passed, {failed} failed and {out} out of scope"
        ))
    })
}

/// Returns the names that the text of a floor holds: each line that is not
/// empty and does not open with `#`, as the replayer reads them.
#[must_use]
pub fn names(text: &str) -> BTreeSet<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// Returns the name of the vector at `path`, from the root, where it is a
/// vector of the kit: `spec/vectors/<name>.jsonl`.
#[must_use]
pub fn vector(path: &str) -> Option<&str> {
    path.strip_prefix(VECTORS)?
        .strip_prefix('/')?
        .strip_suffix(".jsonl")
        .filter(|name| !name.contains('/'))
}

/// Returns what the floor breaks against the change's base, and the notes on
/// the names that left it; nothing where the change has no base, the base
/// holds no floor, or no name is judged.
fn against_the_base(context: &Context, system: &dyn System) -> (Outcome, Vec<String>) {
    let Some((_, from, paths)) = context.judged() else {
        return (Outcome::default(), Vec::new());
    };
    let floor_then = match branch::at_base(system, &context.root, from, &[PASSED]) {
        Ok(texts) => texts
            .first()
            .map_or_else(BTreeSet::new, |(_, text)| names(text)),
        Err(failed) => return (Outcome::failed(failed), Vec::new()),
    };
    let floor_now = system
        .read(&context.root.join(PASSED))
        .map_or_default(|text| names(&text));
    let changed_paths: Vec<&str> = paths
        .iter()
        .map(|changed| changed.path.as_str())
        .filter(|path| vector(path).is_some())
        .collect();
    let changed: BTreeSet<String> = changed_paths
        .iter()
        .filter_map(|path| vector(path))
        .map(str::to_owned)
        .collect();
    if judged::names(&floor_then, &floor_now, &changed).is_empty() {
        return (Outcome::default(), Vec::new());
    }
    let then: BTreeMap<String, steps::Recorded> =
        match branch::at_base_together(system, &context.root, from, &changed_paths) {
            Ok(texts) => texts
                .iter()
                .filter_map(|(path, text)| Some((vector(path)?.to_owned(), steps::recorded(text))))
                .collect(),
            Err(failed) => return (Outcome::failed(failed), Vec::new()),
        };
    let now: BTreeMap<String, steps::Recorded> = system
        .list(&context.root.join(VECTORS))
        .iter()
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?.strip_suffix(".jsonl")?;
            let text = system.read(path).ok()?;
            Some((name.to_owned(), steps::recorded(&text)))
        })
        .collect();
    let trailers = match branch::trailers(system, &context.root, from) {
        Ok(trailers) => trailers,
        Err(failed) => return (Outcome::failed(failed), Vec::new()),
    };
    let sides = judged::Sides {
        floor_then: &floor_then,
        floor_now: &floor_now,
        changed: &changed,
        then: &then,
        now: &now,
    };
    let found = judged::judge(&sides, &trailers);
    (Outcome::found(found.findings), found.notes)
}
