// SPDX-License-Identifier: Apache-2.0
//! The merge, the owners' bypass, and the walk that a merge starts.
//!
//! **The merge** is by squash, at the exact commit that was checked: GitHub
//! refuses it when the head has moved. `gh` exits the same way when a rule
//! of `main` refuses the merge as when `gh` itself fails, as with a token
//! that may not write, so `land` does not tell the two apart and does not
//! judge the merge by that exit. It reads the pull request again: merged, it
//! says the merge's commit; not merged, it gives everything `gh` printed as
//! the refusal. So nothing is taken for merged that is not. Where that
//! second read fails, whether it merged is not known, and that is a tool's
//! failure.
//!
//! **The bypass.** GitHub asks a code owner's approval of a change to a held
//! path only where someone other than that owner opened it. The project's
//! agents open their changes from the maintainer's account, a code owner's,
//! so the rule asks nothing of them and `land` passes no bypass: the rule on
//! `main` judges the merge whole. Dependabot's change to a held path is the
//! one that is asked for an approval, and `GOVERNANCE.md` has an agent merge
//! it through the owners' bypass: `land` then passes `--admin`, and a note
//! says so. It never approves a review. Whether a path is held is
//! [`held::holds`]'s to say, of each changed path and of a renamed file's
//! earlier path.
//!
//! **The walk.** A push to `main` runs `verify` alone, so the walk of the
//! model and the kernel from fresh seeds is a run by hand, and `land` starts
//! it once it has merged a change for which the stage `replay` would run,
//! by that stage's own decision over the change's paths (the kit's vectors,
//! the floor, the replayer, the kernel, and the files that every crate's
//! build reads), or a change to a model. It does not wait for the run:
//! whoever landed the change reads it, as `docs/kit.md` says.

use crate::ci::{WORKFLOW, held};
use crate::context::{self, Change, Context, MODELS};
use crate::finding::{Finding, ToolFailure};
use crate::stage::{Decision, Stage};
use crate::stages::replay::Replay;

use super::github::{Bypass, Changed, Github, Pull};
use super::places::{self, Pages};
use super::{LINT, MAIN, RULE, whose};

/// Returns the held path for which the merge of `pull` goes through the
/// owners' bypass: the first that Dependabot's change touches, and none for
/// any other change.
#[must_use]
pub fn bypass(pull: &Pull, files: &[Changed]) -> Option<&'static str> {
    whose::dependabot(&pull.author)
        .then(|| files.iter().flat_map(Changed::paths).find_map(held::holds))
        .flatten()
}

/// Returns the note that says the merge goes through the owners' bypass.
#[must_use]
pub fn bypass_note(pull: &Pull, held: Option<&str>) -> Option<String> {
    held.map(|held| {
        format!(
            "The merge of the pull request #{} goes through the owners' bypass (`--admin`): Dependabot opened it and it changes the held path `{held}`, so GitHub asks a code owner's approval of it, and `{RULE}` has an agent merge such a change through that bypass.",
            pull.number
        )
    })
}

/// Merges `pull` by squash at its head with `message`, and returns the
/// merge's commit, or the refusal that gives what `gh` printed.
///
/// # Errors
///
/// Returns a failure of `gh` when it does not start, or when the pull
/// request cannot be read after the merge was asked for, so that whether it
/// merged is not known.
pub fn squash(
    github: &Github<'_>,
    pull: &Pull,
    message: &str,
    held: Option<&str>,
    pages: &Pages<'_>,
) -> Result<Result<String, Finding>, ToolFailure> {
    let bypass = held.map_or(Bypass::None, |_| Bypass::Owners);
    let said = github.merge(pull, message, bypass)?;
    let merged = github.merged(pull.number).map_err(|failure| {
        ToolFailure::new(
            &failure.tool,
            &format!(
                "The merge of the pull request #{} was asked for, and whether it merged is not known. {}",
                pull.number, failure.message
            ),
            &format!(
                "Run `gh pr view {} --json state,mergeCommit` to read whether it merged, before anything else.",
                pull.number
            ),
        )
    })?;
    Ok(merged.ok_or_else(|| {
        let said = if said.is_empty() {
            "`gh` printed nothing".to_owned()
        } else {
            format!("`gh` said: {said}")
        };
        pages.finding(
            LINT,
            &places::GUARDS_MAIN,
            &format!(
                "GitHub did not merge the pull request #{} at `{}`. {said}",
                pull.number, pull.head
            ),
            &format!(
                "Mend what it names, and run `cargo xtask land {}` again; `gh pr view {} --json mergeStateStatus,mergeable` says what GitHub holds against the merge.",
                pull.number, pull.number
            ),
        )
    }))
}

/// Returns whether the change touches what is walked: a model, or a path
/// for which the stage `replay` would run, by its own decision over the
/// change's paths, a renamed file's earlier path among them.
#[must_use]
pub fn walked(context: &Context, files: &[Changed]) -> bool {
    let models = format!("{MODELS}/");
    let paths: Vec<context::Changed> = files
        .iter()
        .flat_map(Changed::paths)
        .map(|path| context::Changed {
            path: path.to_owned(),
            deleted: false,
        })
        .collect();
    if paths
        .iter()
        .any(|changed| changed.path.starts_with(&models))
    {
        return true;
    }
    let mut merged = context.clone();
    merged.change = Change::Known {
        base: MAIN.to_owned(),
        from: MAIN.to_owned(),
        paths,
    };
    match Replay.decide(&merged) {
        Decision::Run => true,
        Decision::Skip(_) => false,
    }
}

/// Starts the walk on `main`, and returns the line that says so and the
/// note on how its run is read.
///
/// # Errors
///
/// Returns a failure of `gh` when the run did not start.
pub fn walk(github: &Github<'_>) -> Result<(String, String), ToolFailure> {
    let said = github.walk()?;
    let run = said
        .split_whitespace()
        .find(|word| word.starts_with("https://"))
        .unwrap_or("started");
    Ok((
        format!("walk={run}"),
        format!(
            "The change touches what is walked, so the walk of the model and the kernel was started on `main` by hand, a run of `{WORKFLOW}`; `land` does not wait for it. Whoever landed the change reads the run: `gh run list --workflow {} --event workflow_dispatch --limit 1` names it.",
            WORKFLOW.rsplit('/').next().unwrap_or(WORKFLOW)
        ),
    ))
}
