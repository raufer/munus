// SPDX-License-Identifier: Apache-2.0
//! Check 0: the `land` that runs is the code of `main`.
//!
//! `cargo xtask` builds and runs the checkout's own code, so `land` run from
//! a change's branch would be that change's `land`, with whatever it did to
//! the checks. It refuses unless the checkout's `HEAD` is the commit that
//! `main` is at on GitHub, and the checkout holds no path that differs from
//! that commit, an untracked file among them: an untracked `build.rs` beside
//! the tool's manifest would be built and run. The commit of `main` is
//! GitHub's own answer, never the checkout's remote-tracking branch, and
//! nothing is fetched. So the merge's message lives in a file outside the
//! checkout.

use std::path::Path;

use crate::finding::{Finding, ToolFailure};
use crate::system::{Invocation, System};

use super::{HUB, MAIN, refusal};

/// The move that clears either refusal.
const MOVE: &str = "Run it from a clean checkout of `main`: `git switch main`, then `git pull --ff-only`; keep the merge's message in a file outside the checkout.";

/// Returns the refusal of a checkout that is not `main`'s commit, `main`,
/// as GitHub has it, or that holds a path that differs from its commit.
///
/// # Errors
///
/// Returns a failure of `git` when it cannot say the checkout's commit or
/// its state.
pub fn check(system: &dyn System, root: &Path, main: &str) -> Result<Option<Finding>, ToolFailure> {
    let head = git(system, root, &["rev-parse", "HEAD"])?;
    let head = head.trim();
    if head != main {
        return Ok(Some(refusal(
            HUB,
            1,
            &format!(
                "The checkout is at `{head}`, and `{MAIN}` is at `{main}` on GitHub, so the `land` that runs here is not the code of `{MAIN}`"
            ),
            MOVE,
        )));
    }
    let status = git(system, root, &["status", "--porcelain"])?;
    let differing: Vec<&str> = status
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    Ok(differing.first().map(|first| {
        refusal(
            HUB,
            1,
            &format!(
                "The checkout holds {} path(s) that differ from its commit, `{}` first, so the `land` that runs here is not the code of `{MAIN}`",
                differing.len(),
                first.trim()
            ),
            MOVE,
        )
    }))
}

/// Runs git at `root`, and returns what it printed when it succeeded.
fn git(system: &dyn System, root: &Path, args: &[&str]) -> Result<String, ToolFailure> {
    let invocation = Invocation::new("git", args, root);
    let fix = format!(
        "Run `{}` in the checkout to read its error; `land` runs from a checkout of the repository",
        invocation.shown()
    );
    match system.run(&invocation) {
        Ok(output) if output.succeeded() => Ok(output.stdout),
        Ok(output) => Err(ToolFailure::new(
            "git",
            &format!(
                "`{}` failed while the checkout was read. It printed: {}",
                invocation.shown(),
                output.last_words()
            ),
            &fix,
        )),
        Err(_) => Err(ToolFailure::new(
            "git",
            &format!("`{}` could not start.", invocation.shown()),
            &fix,
        )),
    }
}
