// SPDX-License-Identifier: Apache-2.0
//! Checks 6 and 7: the head is not behind `main`, and no review thread is
//! open.
//!
//! GitHub holds the first itself, with no bypass. `land` asks first, so that
//! the refusal names the move: `main` is merged into the branch, which is
//! never rebased, as the fifth step of `CONTRIBUTING.md` says, and what
//! moved is read before a record names the new head.
//!
//! The second GitHub also holds, and the owners' bypass lifts it with the
//! approval it was passed for. `GOVERNANCE.md` grants that bypass for the
//! approval alone, so `land` holds the threads itself. Each open thread is a
//! finding at the thread's own place.

use crate::finding::Finding;

use super::github::{Pull, Thread};
use super::places::{self, Pages};
use super::{LINT, MAIN, refusal};

/// Returns the refusal of a head that lacks `behind` commits of `main`.
#[must_use]
pub fn behind(pull: &Pull, behind: u64, pages: &Pages<'_>) -> Option<Finding> {
    (behind > 0).then(|| {
        pages.finding(
            LINT,
            &places::UP_TO_DATE,
            &format!(
                "The head `{}` of the pull request #{} is behind `{MAIN}` by {behind} commit(s)",
                pull.head, pull.number
            ),
            &format!(
                "Merge `{MAIN}` into the branch, never a rebase, and push; what moved is read before a record names the head it then has."
            ),
        )
    })
}

/// Returns a refusal for each review thread of `threads` that is open.
#[must_use]
pub fn threads(pull: &Pull, threads: &[Thread]) -> Vec<Finding> {
    threads
        .iter()
        .filter(|thread| !thread.resolved)
        .map(|thread| {
            refusal(
                &thread.path,
                thread.line,
                &format!(
                    "A review thread of the pull request #{} is open here",
                    pull.number
                ),
                "Answer it in the thread, and have whoever accepts the change resolve it.",
            )
        })
        .collect()
}
