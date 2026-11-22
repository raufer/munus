// SPDX-License-Identifier: Apache-2.0
//! A task's end at its deadline (§5): a deadline is a time, and a task ends at the first of its
//! ends. A task's only end by the clock is its deadline; a child task stays open when its parent
//! ends, as the model has it, where the text is silent. What the ending moves, serves and records
//! is the ending's own (§4.5).

use crate::saying::{ending, task};
use crate::shape::ask::Fault;
use crate::shape::ledger::Time;
use crate::shape::task::{Ending, Task};

/// Returns the deadline of an open task where it has come by `now`, so that its end falls due:
/// the deadline at the instant itself included (§5, §8.2); none for a task that has ended, or
/// whose deadline is still to come, and none for a copy under a line, whose deadline is its set's
/// and is never read of the copy itself (§4.7, §8.2, step 4).
#[must_use]
pub fn come(found: &Task, now: Time) -> Option<Time> {
    if task::history(found).set.is_some() {
        return None;
    }
    task::deadline(task::envelope(found)).filter(|at| task::open(found) && *at <= now)
}

/// Returns a task expired at its deadline `at`: closed `expired` at the time it fell due, as a
/// hold that lapses is ended at its time, and the custody it was under ended with it (§4.5, §5).
///
/// # Errors
///
/// A [`Fault`] for a task that has already ended: a task ends exactly once (§4.5).
pub fn expired(found: Task, at: Time) -> Result<Task, Fault> {
    ending::closed(found, Ending::Expired, at)
}
