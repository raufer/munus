// SPDX-License-Identifier: Apache-2.0
//! A checkout's state, asked of git: its head, its branch, the paths that
//! differ from its commit, and whether its index holds an unmerged path.
//!
//! `cargo xtask land` and the hooks each ask these of the checkout they
//! run in. Each question is asked here, once, the one way ([`ask_git`]): so
//! the two commands read one state by one question, and none writes the
//! index back as it answers.

use std::path::Path;

use crate::system::{System, Unanswered, ask_git};

/// The question for the paths that differ from the checkout's commit. It
/// states `--untracked-files=all` itself: a machine's own setting can make
/// a bare `git status` leave untracked files out.
const STATUS: [&str; 3] = ["status", "--porcelain", "--untracked-files=all"];

/// Returns the commit that the checkout at `root` is at.
///
/// # Errors
///
/// Returns the question when git did not answer it.
pub fn head(system: &dyn System, root: &Path) -> Result<String, Unanswered> {
    ask_git(system, &["rev-parse", "HEAD"], root).map(|output| output.stdout.trim().to_owned())
}

/// Returns the branch that is checked out at `root`; none on a detached
/// head, for which git exits other than 0 and prints nothing.
///
/// # Errors
///
/// Returns the question when git did not start.
pub fn branch(system: &dyn System, root: &Path) -> Result<Option<String>, Unanswered> {
    match ask_git(
        system,
        &["symbolic-ref", "--quiet", "--short", "HEAD"],
        root,
    ) {
        Ok(output) => {
            let name = output.stdout.trim();
            Ok((!name.is_empty()).then(|| name.to_owned()))
        }
        Err(Unanswered { left: Ok(_), .. }) => Ok(None),
        Err(unanswered) => Err(unanswered),
    }
}

/// Returns each path of the checkout at `root` that differs from its
/// commit, an untracked file among them, as `git status --porcelain` prints
/// its line.
///
/// # Errors
///
/// Returns the question when git did not answer it.
pub fn differing(system: &dyn System, root: &Path) -> Result<Vec<String>, Unanswered> {
    ask_git(system, &STATUS, root).map(|output| {
        output
            .stdout
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_owned)
            .collect()
    })
}

/// Returns whether the index of the checkout at `root` holds an unmerged
/// path, as after a merge, a cherry-pick or a popped stash that stopped at
/// a conflict.
///
/// # Errors
///
/// Returns the question when git did not answer it.
pub fn unmerged(system: &dyn System, root: &Path) -> Result<bool, Unanswered> {
    ask_git(system, &["ls-files", "--unmerged"], root)
        .map(|output| !output.stdout.trim().is_empty())
}
