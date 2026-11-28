// SPDX-License-Identifier: Apache-2.0
//! The one way the hooks and the reader of the changed set start git:
//! [`Invocation::git`], which only asks.
//!
//! git's optional locks are off for it, so that a question such as
//! `git status` does not write the index back as it answers. They are
//! switched off by the variable and not by the option `--no-optional-locks`,
//! which git reads as the same: a git that git starts inherits the
//! variable, and the command line stays the one a person types.
//!
//! One thing the switch does not stop: `git diff` against a commit still
//! brings up to date the times that the index keeps of files whose content
//! has not moved, and git has no switch for that which leaves its answer as
//! it is.

use std::path::Path;

use super::Invocation;

/// The variable by which git is told to take no lock it can do without.
pub const OPTIONAL_LOCKS: &str = "GIT_OPTIONAL_LOCKS";

impl Invocation {
    /// Returns an invocation of git with `args`, run in `folder`, with
    /// git's optional locks off.
    #[must_use]
    pub fn git(args: &[&str], folder: &Path) -> Self {
        Self::new("git", args, folder).with_env(OPTIONAL_LOCKS, "0")
    }
}

#[cfg(test)]
mod tests {
    use super::{Invocation, OPTIONAL_LOCKS};
    use std::path::Path;

    /// git is started with its optional locks off, and with the words it is
    /// given and no other.
    ///
    /// Scenario: an invocation of git with the words `status --porcelain`,
    /// in the folder `/r`.
    ///
    /// Expected behavior:
    /// - it is shown as `git status --porcelain`, and runs in `/r`;
    /// - the one variable it sets is `GIT_OPTIONAL_LOCKS`, to `0`.
    #[test]
    fn git_is_started_with_its_optional_locks_off_and_with_the_words_it_is_given() {
        let asked = Invocation::git(&["status", "--porcelain"], Path::new("/r"));

        assert_eq!(asked.shown(), "git status --porcelain");
        assert_eq!(asked.cwd, Path::new("/r"));
        assert_eq!(asked.env, [(OPTIONAL_LOCKS.to_owned(), "0".to_owned())]);
    }
}
