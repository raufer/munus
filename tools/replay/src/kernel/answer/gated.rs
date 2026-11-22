// SPDX-License-Identifier: Apache-2.0
//! The kernel's questions about gated acts, answered from the driver's space: a gated act by its
//! id, the messages that wait at their gates in a group of the repeats guard, and the rules a step
//! that states a gate is answered with.
//!
//! A message counts for the repeats guard while it waits at its gate, from its admission and
//! within the guard's window, as the model counts it (§6.7): its group is the seat its author
//! acted as, its address, its content's digest, and nothing it is about.

use kernel::shape::act::{Act, Gated, Opens, Waiting};
use kernel::shape::ask::{Answers, kind};
use kernel::shape::ledger::{Digest, Fact, Id, Time};
use kernel::shape::parties::{Author, Party};
use kernel::shape::rules::{Gate, Scope};

use crate::kernel::Kernel;

/// Returns the table a step starts with where it states `gate`: the rules that may match a send
/// already answered, the lines in force and one clause of the charter that gates the send so,
/// since the kit states what a rule decided (§5); an empty table where it states none.
#[must_use]
pub fn ruled(space: &Kernel, gate: Option<Gate>) -> Answers {
    let mut known = Answers::default();
    if let Some(gate) = gate {
        known.put::<kind::Rules>(
            (Scope::Space(space.start.space.clone()), Act::Send),
            space.start.gating(gate),
        );
    }
    known
}

/// Returns the gated act the plane made under `id`, where the state holds one.
#[must_use]
pub fn found(space: &Kernel, id: &Id) -> Option<Gated> {
    match space.state.facts.get(id) {
        Some(Fact::Gated(gated)) => Some(gated.clone()),
        Some(Fact::Role(_) | Fact::Hold(_) | Fact::Message(_) | Fact::Task(_)) | None => None,
    }
}

/// Returns the id the plane made for a gated act.
#[must_use]
pub const fn id(gated: &Gated) -> &Id {
    match gated {
        Gated::Waiting(waiting) => &waiting.id,
        Gated::Passed(passed) => &passed.id,
        Gated::Ended(ended) => &ended.id,
    }
}

/// Returns a gated act's author.
#[must_use]
pub const fn author(gated: &Gated) -> &Author {
    match gated {
        Gated::Waiting(waiting) => &waiting.author,
        Gated::Passed(passed) => &passed.author,
        Gated::Ended(ended) => &ended.author,
    }
}

/// One group of the repeats guard: from a seat, to an address, with one content's digest, about
/// one fact or none, counted at a time within a window.
#[derive(Clone, Copy, Debug)]
pub struct Group<'a> {
    /// The seat it is said from.
    pub from: &'a Party,
    /// The address it is to.
    pub to: &'a Party,
    /// Its content's digest.
    pub content: &'a Digest,
    /// What it is about.
    pub about: Option<&'a Id>,
    /// The guard's window.
    pub window: Time,
    /// The time it is counted at.
    pub now: Time,
}

/// Returns how many messages wait at their gates in `group`, admitted less than its window
/// before it is counted, the gated act `besides` left out where one is.
#[must_use]
pub fn repeating(space: &Kernel, group: &Group<'_>, besides: Option<&Id>) -> usize {
    space
        .state
        .facts
        .values()
        .filter_map(|fact| match fact {
            Fact::Gated(Gated::Waiting(waiting)) => Some(waiting),
            Fact::Gated(Gated::Passed(_) | Gated::Ended(_))
            | Fact::Role(_)
            | Fact::Hold(_)
            | Fact::Message(_)
            | Fact::Task(_) => None,
        })
        .filter(|waiting| besides != Some(&waiting.id) && counts(waiting, group))
        .count()
}

/// Returns whether a gated send that waits counts in `group`.
fn counts(waiting: &Waiting, group: &Group<'_>) -> bool {
    let from = match &waiting.author {
        Author::Principal {
            principal: _,
            seat,
            capacity: _,
            chain: _,
        } => Party::Seat(seat.clone()),
        Author::Owner(_) | Author::Plane(_) => return false,
    };
    let Opens::Send(opened) = &waiting.opens;
    from == *group.from
        && Party::Seat(opened.to.clone()) == *group.to
        && opened.content == *group.content
        && group.about.is_none()
        && waiting.admitted.0.saturating_add(group.window.0) > group.now.0
}

#[cfg(test)]
mod tests;
