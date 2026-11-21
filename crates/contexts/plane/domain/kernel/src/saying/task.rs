// SPDX-License-Identifier: Apache-2.0
//! What a task reads as (§4.5, §6.7): its position, whether it is unattended, its sender and its
//! deadline.

use crate::shape::envelope::{End, Envelope, Label};
use crate::shape::ledger::{Id, Time};
use crate::shape::parties::Party;
use crate::shape::task::Task;

/// A task's position, a view (§4.5): its own position, or one of the two that are read off
/// other facts in place of `waiting`, `taken` or `working`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Position {
    /// It waits at a cap of its address.
    Gated,
    /// The plane has it.
    Waiting,
    /// A holder has it in hand, and nothing is owed yet.
    Taken,
    /// A holder has it, and the seat has taken it on.
    Working,
    /// A question on it is open.
    InputRequired,
    /// The plane took it back at one of its two lines.
    SetAside,
    /// It has ended.
    Closed,
}

/// Returns the position a task reads as (§4.5). A question and a set-aside are facts of their
/// own, which no act the kernel takes yet makes, so a task reads as its own position.
#[must_use]
pub const fn position(task: &Task) -> Position {
    match task {
        Task::Gated(_) => Position::Gated,
        Task::Waiting(_) => Position::Waiting,
        Task::Taken(_) => Position::Taken,
        Task::Working(_) => Position::Working,
        Task::Closed(_) => Position::Closed,
    }
}

/// Returns whether a task is unattended (§6.7): open and started, no turn has shown it and run
/// to its end, and the seat has not taken it on.
#[must_use]
pub const fn unattended(task: &Task) -> bool {
    match task {
        Task::Waiting(waiting) => waiting.taken_on.is_none(),
        Task::Taken(_) => true,
        Task::Gated(_) | Task::Working(_) | Task::Closed(_) => false,
    }
}

/// Returns a task's id.
#[must_use]
pub const fn id(task: &Task) -> &Id {
    match task {
        Task::Gated(gated) => &gated.id,
        Task::Waiting(waiting) => &waiting.id,
        Task::Taken(taken) => &taken.id,
        Task::Working(working) => &working.id,
        Task::Closed(closed) => &closed.id,
    }
}

/// Returns a task's envelope.
#[must_use]
pub const fn envelope(task: &Task) -> &Envelope {
    match task {
        Task::Gated(gated) => &gated.envelope,
        Task::Waiting(waiting) => &waiting.envelope,
        Task::Taken(taken) => &taken.envelope,
        Task::Working(working) => &working.envelope,
        Task::Closed(closed) => &closed.envelope,
    }
}

/// Returns the message a task is the copy of.
#[must_use]
pub const fn message(task: &Task) -> &Id {
    match task {
        Task::Gated(gated) => &gated.message,
        Task::Waiting(waiting) => &waiting.message,
        Task::Taken(taken) => &taken.message,
        Task::Working(working) => &working.message,
        Task::Closed(closed) => &closed.message,
    }
}

/// Returns the party an envelope names as owed: a task's sender (§4.2).
#[must_use]
pub fn sender(envelope: &Envelope) -> Option<&Party> {
    envelope
        .parties
        .iter()
        .find(|(label, _)| *label == Label::Creditor)
        .map(|(_, party)| party)
}

/// Returns the first deadline among an envelope's ends (§5).
#[must_use]
pub fn deadline(envelope: &Envelope) -> Option<Time> {
    envelope.lifetime.ends.iter().find_map(|end| match end {
        End::Deadline(time) => Some(*time),
        End::Lease(_) | End::Term(_) | End::Source(_) | End::Condition(_) => None,
    })
}
