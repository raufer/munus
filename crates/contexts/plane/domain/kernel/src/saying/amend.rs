// SPDX-License-Identifier: Apache-2.0
//! Changing a task (§4.2, §7): its sender's `amend` of its deadline, which leaves a message and
//! gives the task a new generation at once where it asks less, a later deadline; and where it
//! asks more is an offer, which binds when the custodian takes it.

use crate::saying::task;
use crate::shape::envelope::End;
use crate::shape::ledger::{Generation, Id, Time};
use crate::shape::task::Task;

/// An `amend` of a task's deadline, by the party it is owed to (§7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Amend {
    /// The task.
    pub task: Id,
    /// The deadline it asks for.
    pub deadline: Time,
}

/// What an amendment of a deadline does (§7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amended {
    /// It asks less: it holds at once.
    AtOnce,
    /// It asks more: it is an offer.
    Offer,
}

/// Returns what asking for `deadline` of a task whose deadline is `now_due` does: a later one
/// holds at once, an earlier one is an offer; none for the same deadline, an act that would
/// change nothing (§7, §8.1).
#[must_use]
pub fn amended(now_due: Option<Time>, deadline: Time) -> Option<Amended> {
    match now_due {
        Some(due) if deadline == due => None,
        Some(due) if deadline < due => Some(Amended::Offer),
        Some(_) | None => Some(Amended::AtOnce),
    }
}

/// Returns `found` with `deadline` in force, under a new generation (§4.2, §7). An offer made
/// before stays an offer.
#[must_use]
pub fn holding(mut found: Task, deadline: Time) -> Task {
    let (envelope, _) = task::parts_mut(&mut found);
    envelope.lifetime.ends.retain(|end| match end {
        End::Deadline(_) => false,
        End::Lease(_) | End::Term(_) | End::Source(_) | End::Condition(_) => true,
    });
    envelope.lifetime.ends.insert(0, End::Deadline(deadline));
    envelope.lifetime.generation = Generation(envelope.lifetime.generation.0.saturating_add(1));
    found
}

/// Returns `found` with the deadline its custodian takes from the offer in force, under a new
/// generation, and the offer gone; none where nothing is offered (§7).
#[must_use]
pub fn take_offer(mut found: Task) -> Option<Task> {
    let (_, history) = task::parts_mut(&mut found);
    let deadline = history.offer.take()?;
    Some(holding(found, deadline))
}

/// Returns `found` with `deadline` offered to its custodian, in place of any earlier offer (§7).
#[must_use]
pub fn offered(mut found: Task, deadline: Time) -> Task {
    let (_, history) = task::parts_mut(&mut found);
    history.offer = Some(deadline);
    found
}
