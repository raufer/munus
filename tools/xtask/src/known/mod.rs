// SPDX-License-Identifier: Apache-2.0
//! Known findings, and the two trailers: a finding that already exists may be
//! recorded in `known.toml`, so that the list only shrinks, and a change that
//! adds to the list, or removes, skips or loosens a test, needs a trailer
//! that names what it admits.
//!
//! | Id | Rule |
//! |---|---|
//! | `[known]` | the list reads, holds only lints whose entries a stage can judge, and each entry still produces its finding |
//! | `KNOWN-001` | an entry the base lacks, or a size raised above the base's, has a `Known-Finding` trailer that names it |
//! | `TEST-016` | a test the change removes, skips or loosens, or leaves with no `mod` line ([`declared`]), or that pytest's configuration leaves out ([`configured`]), has a `Test-Change` trailer that names it and says why |
//! | `LINTS-002` | no changed file holds a comment that would silence the reader of tests ([`weakened`]) |
//!
//! Three things keep the list shrinking. A listed key is not reported, and a
//! listed key that no longer produces its finding is itself a finding: both
//! are held inside the stage that produces the lint ([`listed::listed`]). An added key,
//! or a raised size, is `KNOWN-001` ([`growth`]). Both trailers are read by
//! git's own parser over the commits of the branch ([`branch`]). The tests are
//! read on copies, so that nothing a change puts in the tree makes the reader
//! read nothing ([`reader`]).
//!
//! What the stage cannot know, it says in its note. Outside a git repository,
//! where the changed set is unknown, it judges the list's form alone: no entry
//! is compared with a base, and no test. On a base of `HEAD` the branch holds
//! no commit of its own, so the change is the uncommitted work, and no trailer
//! is read. In a repository with no commit every entry counts as added, and no trailer
//! can admit one. A shallow history is read as git holds it: a commit cut from
//! it is not read, so its trailers admit nothing.

pub mod branch;
pub mod configured;
pub mod declared;
pub mod facts;
pub mod growth;
pub mod list;
pub mod listed;
pub mod reader;
pub mod weakened;

use crate::context::{Change, Changed, Context, NO_COMMIT};
use crate::finding::Outcome;
use crate::known::list::{List, PATH};
use crate::stage::{Decision, Kind, Stage};
use crate::system::System;

/// The stage that judges the list's form, `KNOWN-001` and `TEST-016`.
#[derive(Clone, Copy, Debug)]
pub struct Known;

impl Stage for Known {
    fn name(&self) -> &'static str {
        "known"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        match &context.change {
            Change::Unknown(_) => Decision::Run,
            Change::Known { paths, .. } if paths.iter().any(watched) => Decision::Run,
            Change::Known { .. } => Decision::Skip(context.change.untouched(
                "neither `known.toml`, nor a file that holds tests, nor one that configures pytest",
            )),
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let head = list::load(system, &context.root);
        let mut outcome = Outcome::found(head.faults.clone());
        let Change::Known { from, paths, .. } = context.against() else {
            return outcome;
        };
        let from = (from != NO_COMMIT).then_some(from.as_str());
        let trailers = match from {
            Some(from) => match branch::trailers(system, &context.root, from) {
                Ok(trailers) => trailers,
                Err(failed) => {
                    outcome.failures.push(failed);
                    return outcome;
                }
            },
            None => Vec::new(),
        };
        if paths.iter().any(|changed| changed.path == PATH) {
            match base_list(system, context, from) {
                Ok(base) => outcome
                    .findings
                    .extend(growth::findings(&head, &base, &trailers)),
                Err(failed) => outcome.absorb(failed),
            }
        }
        let tests: Vec<&Changed> = paths
            .iter()
            .filter(|changed| weakened::holds_tests(&changed.path))
            .collect();
        if !tests.is_empty() {
            outcome.absorb(weakened::judge(context, system, from, &tests, &trailers));
        }
        let configuring: Vec<&Changed> = paths
            .iter()
            .filter(|changed| configured::watched(&changed.path))
            .collect();
        if let (Some(from), false) = (from, configuring.is_empty()) {
            outcome.absorb(configured::judge(
                context,
                system,
                from,
                &configuring,
                &trailers,
            ));
        }
        outcome
    }

    fn detail(&self, context: &Context) -> Option<String> {
        match context.against() {
            Change::Unknown(_) => Some(
                "The changed set is unknown, so it judged the form of `known.toml` alone: no entry was compared with a base, and no test."
                    .to_owned(),
            ),
            Change::Known { from, .. } if from == NO_COMMIT => Some(
                "The repository holds no commit, so every entry counts as added, and no trailer can admit one."
                    .to_owned(),
            ),
            Change::Known { base, .. } if base == "HEAD" => Some(
                "The base is `HEAD`, so the branch holds no commit of its own and no trailer was read."
                    .to_owned(),
            ),
            Change::Known { .. } => None,
        }
    }
}

/// Returns whether a change to this path concerns the stage.
fn watched(changed: &Changed) -> bool {
    changed.path == PATH
        || weakened::holds_tests(&changed.path)
        || configured::watched(&changed.path)
}

/// The list as the base holds it; none in a repository with no commit.
fn base_list(system: &dyn System, context: &Context, from: Option<&str>) -> Result<List, Outcome> {
    let Some(from) = from else {
        return Ok(List::default());
    };
    match branch::at_base(system, &context.root, from, &[PATH]) {
        Ok(texts) => Ok(texts
            .first()
            .map_or_else(List::default, |(_, text)| list::read(text))),
        Err(failed) => Err(Outcome::failed(failed)),
    }
}
