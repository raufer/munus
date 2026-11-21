// SPDX-License-Identifier: Apache-2.0
//! The conformance kit: every vector under `spec/vectors/`, replayed against
//! the kernel's driver by the tool `replay`, as `cargo run -p replay` starts
//! it in the build that the tests made, held to the floor under it,
//! `spec/passed.txt`: the vectors that pass, which only grows.
//!
//! The replayer prints each vector that failed as a finding in the
//! repository's form, `[replay] path:line: what — fix: how`, and each breach
//! of the floor the same way: a vector the floor names that is now out of
//! scope, and a vector that passes and that the floor does not name. A vector
//! out of scope that the floor does not name is no finding. The stage reads
//! those lines back, and its note gives the replayer's counts of what passed,
//! failed and was out of scope.
//!
//! Against the change's base, the stage holds the floor itself: a name the
//! base held that is gone while its vector is still under `spec/vectors/`,
//! and a floor of fewer names than the base's, are each a finding. No
//! trailer admits either.
//!
//! It runs for a change to the vectors, to the floor, to the replayer, to the
//! kernel whose driver it is, or to the workspace's build.

use std::collections::BTreeSet;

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
        outcome.absorb(against_the_base(context, system));
        match counts(&output.stderr) {
            Some(counts) => outcome.noted(format!(
                "It replayed {counts}, against the kernel's driver; a vector out of scope is no finding unless `{PASSED}` names it."
            )),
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

/// Returns what the floor breaks against the change's base; nothing where the
/// change has no base, or the base holds no floor.
fn against_the_base(context: &Context, system: &dyn System) -> Outcome {
    let Some((_, from, _)) = context.judged() else {
        return Outcome::default();
    };
    let base = match branch::at_base(system, &context.root, from, &[PASSED]) {
        Ok(texts) => texts
            .first()
            .map_or_else(BTreeSet::new, |(_, text)| names(text)),
        Err(failed) => return Outcome::failed(failed),
    };
    let now = system
        .read(&context.root.join(PASSED))
        .map_or_default(|text| names(&text));
    let held: BTreeSet<String> = system
        .list(&context.root.join(VECTORS))
        .iter()
        .filter_map(|path| path.file_name()?.to_str()?.strip_suffix(".jsonl"))
        .map(str::to_owned)
        .collect();
    Outcome::found(shrunk(&base, &now, &held))
}

/// Returns the findings of a floor that names `now` against a base that
/// named `base`, where `held` names the vectors under `spec/vectors/`: each
/// name the base held that is gone while its vector is held, and a floor of
/// fewer names than the base's.
#[must_use]
pub fn shrunk(
    base: &BTreeSet<String>,
    now: &BTreeSet<String>,
    held: &BTreeSet<String>,
) -> Vec<Finding> {
    let mut found: Vec<Finding> = base
        .iter()
        .filter(|name| !now.contains(*name) && held.contains(*name))
        .map(|name| {
            Finding::new(
                LINT,
                PASSED,
                1,
                &format!(
                    "The vector `{name}` was named at the base, and the file names it no longer, while `{VECTORS}/{name}.jsonl` still holds it"
                ),
                "Name it again: a vector that passed stays passed, and the file only grows",
            )
        })
        .collect();
    if now.len() < base.len() {
        found.push(Finding::new(
            LINT,
            PASSED,
            1,
            &format!(
                "The file names {} vectors, and the base named {}",
                now.len(),
                base.len()
            ),
            "Name again each vector that the base named, under its name in `spec/vectors/`: the file only grows",
        ));
    }
    found
}
