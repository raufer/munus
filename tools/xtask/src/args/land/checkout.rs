// SPDX-License-Identifier: Apache-2.0
//! Check 0: the `land` that runs is the code of `main`.
//!
//! `cargo xtask` builds and runs the checkout's own code, so `land` run from
//! a change's branch would be that change's `land`, with whatever it did to
//! the checks. It refuses unless:
//!
//! - the checkout's `HEAD` is the commit that `main` is at on GitHub, by
//!   GitHub's own answer, never the checkout's remote-tracking branch, and
//!   nothing is fetched;
//! - git reports no path that differs from that commit, an untracked file
//!   among them, since an untracked `build.rs` beside the tool's manifest
//!   would be built and run. The question is the one the hooks ask of
//!   their checkout, and states `--untracked-files=all` itself
//!   ([`checkout::differing`]);
//! - no tracked file is marked for git to pass over (`assume-unchanged`,
//!   `skip-worktree`), since git reports no change to such a file.
//!   `git ls-files -v` tags each tracked file, `H` where it has no mark.
//!
//! So the merge's message lives in a file outside the checkout.
//!
//! What it does not see is a path that git ignores, by the tree's own
//! `.gitignore` or by an exclude file of the machine's. That is enough for
//! what the check is for: it keeps a change's `land` from running by
//! accident, and is no defence against a checkout that its own user
//! arranged.

use std::path::Path;

use crate::change::checkout;
use crate::finding::{Finding, ToolFailure};
use crate::system::{System, Unanswered, ask_git};

use super::places::{self, Pages};
use super::{LINT, MAIN};

/// Returns the move that clears a checkout at another commit, or with other
/// paths.
fn the_move() -> String {
    format!(
        "Run it from a clean checkout of `{MAIN}`: `git switch {MAIN}`, then `git pull --ff-only`; keep the merge's message in a file outside the checkout."
    )
}

/// The tag that `git ls-files -v` gives a tracked file with no mark.
const UNMARKED: &str = "H ";

/// Returns the refusal of a checkout that is not `main`'s commit, `main`,
/// as GitHub has it, that holds a path that differs from its commit, or
/// that holds a tracked file git is told to pass over.
///
/// # Errors
///
/// Returns a failure of `git` when it cannot say the checkout's commit, its
/// state or its files.
pub fn check(
    system: &dyn System,
    root: &Path,
    main: &str,
    pages: &Pages<'_>,
) -> Result<Option<Finding>, ToolFailure> {
    let head = checkout::head(system, root).map_err(|unanswered| failed(&unanswered))?;
    if head != main {
        return Ok(Some(pages.finding(
            LINT,
            &places::BY_LAND,
            &format!(
                "The checkout is at `{head}`, and `{MAIN}` is at `{main}` on GitHub, so the `land` that runs here is not the code of `{MAIN}`"
            ),
            &the_move(),
        )));
    }
    let differing = checkout::differing(system, root).map_err(|unanswered| failed(&unanswered))?;
    if let Some(first) = differing.first() {
        return Ok(Some(pages.finding(
            LINT,
            &places::BY_LAND,
            &format!(
                "The checkout holds {} path(s) that differ from its commit, `{}` first, so the `land` that runs here is not the code of `{MAIN}`",
                differing.len(),
                first.trim()
            ),
            &the_move(),
        )));
    }
    let files = ask_git(system, &["ls-files", "-v"], root)
        .map_err(|unanswered| failed(&unanswered))?
        .stdout;
    let marked: Vec<&str> = files
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with(UNMARKED))
        .collect();
    Ok(marked.first().map(|first| {
        pages.finding(
            LINT,
            &places::BY_LAND,
            &format!(
                "The checkout holds {} tracked file(s) that git is told to pass over, `{}` first as `git ls-files -v` tags it, so a change to one would not show, and the `land` that runs here may not be the code of `{MAIN}`",
                marked.len(),
                first.trim()
            ),
            &format!(
                "Run it from a fresh clone of `{MAIN}`, or clear each mark: `git update-index --no-assume-unchanged <path>`, then `git update-index --no-skip-worktree <path>`."
            ),
        )
    }))
}

/// Returns git's failure for a question of the checkout that it did not
/// answer.
fn failed(unanswered: &Unanswered) -> ToolFailure {
    ToolFailure::new(
        "git",
        &unanswered.sentence("the checkout was read"),
        &format!(
            "Run `{}` in the checkout to read its error; `land` runs from a checkout of the repository",
            unanswered.shown()
        ),
    )
}
