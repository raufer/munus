// SPDX-License-Identifier: Apache-2.0
//! The default guards (§6.7): the grammar's lines, which a send meets, in which order, the repeats
//! guard, the groups of the measures over live facts a task and a gated act count in, and the line
//! on a selection's size.
//!
//! A guard in force is a clause of the grammar named for it; a guard whose line is set to none
//! is no clause at all, and holds nothing. Of the guards a send meets at its admission, only repeats
//! is built here: every other one with a line stops the send as not built. A send to a selection
//! meets each guard once for each address, and the line on its size, which the kernel holds at the
//! grammar's default as its own.

use alloc::vec;
use alloc::vec::Vec;

use crate::saying::task::{self, Position};
use crate::shape::act::{Opens, Waiting};
use crate::shape::ask::NotBuilt;
use crate::shape::ledger::{Counts, Digest, Grouped, Id, Measure, Name};
use crate::shape::parties::{Author, Party};
use crate::shape::rules::{Clause, Gate};
use crate::shape::saying::Message;
use crate::shape::seats::Seat;
use crate::shape::task::Task;

/// A guard of the grammar, by its name in §6.7.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Guard {
    /// `hops`: how deep a chain of sends may go.
    Hops,
    /// `repeats`: a message said again while the first is unattended.
    Repeats,
    /// `rate`: the messages one principal says in an hour.
    Rate,
    /// `burst`: the messages one principal says in a minute.
    Burst,
    /// `limit for a pair`: the exchanges between two parties.
    Pair,
    /// `unattended`: the cap of an address's unattended tasks.
    Unattended,
    /// `gated`: the cap of an address's gated tasks.
    Gated,
    /// `share`: a principal's share of each cap.
    Share,
    /// `selections`: how many seats a selection may name.
    Selections,
    /// `showings`: the turns that may show a task and end with nothing about it.
    Showings,
    /// `releases`: how often a task may be given back.
    Releases,
    /// `turns`: how long a turn may stay open.
    Turns,
    /// `taken, not fetched`: how long a task taken at a door may go unfetched.
    Unfetched,
    /// `wakes`: how often a sleeping agent is started.
    Wakes,
    /// `fold`: how close arrivals fold into one wake.
    Fold,
    /// `wakes share`: a principal's share of the wakes.
    WakesShare,
    /// `spend on wakes`: the estimated cost of a wake.
    SpendOnWakes,
}

/// Each guard with its name in §6.7, which names its clause.
const NAMES: [(Guard, &str); 17] = [
    (Guard::Hops, "hops"),
    (Guard::Repeats, "repeats"),
    (Guard::Rate, "rate"),
    (Guard::Burst, "burst"),
    (Guard::Pair, "limit for a pair"),
    (Guard::Unattended, "unattended"),
    (Guard::Gated, "gated"),
    (Guard::Share, "share"),
    (Guard::Selections, "selections"),
    (Guard::Showings, "showings"),
    (Guard::Releases, "releases"),
    (Guard::Turns, "turns"),
    (Guard::Unfetched, "taken, not fetched"),
    (Guard::Wakes, "wakes"),
    (Guard::Fold, "fold"),
    (Guard::WakesShare, "wakes share"),
    (Guard::SpendOnWakes, "spend on wakes"),
];

/// The guards a send meets, in admission's order (§8.1): hops last of its parent and turn,
/// then the guards on messages, repeats, the rate, the burst and the limit for a pair, then the
/// caps on open tasks, each cap before its share.
pub const SEND: [Guard; 8] = [
    Guard::Hops,
    Guard::Repeats,
    Guard::Rate,
    Guard::Burst,
    Guard::Pair,
    Guard::Unattended,
    Guard::Gated,
    Guard::Share,
];

impl Guard {
    /// Returns its name in §6.7.
    #[must_use]
    pub fn name(self) -> &'static str {
        NAMES
            .iter()
            .find(|(guard, _)| *guard == self)
            .map_or("", |(_, name)| *name)
    }

    /// Returns the guard a clause of the grammar is the line of, where it is one.
    #[must_use]
    pub fn of(clause: &Clause) -> Option<Self> {
        NAMES
            .iter()
            .find(|(_, name)| clause.name.0 == *name)
            .map(|(guard, _)| *guard)
    }
}

/// Returns the guards in force among `clauses` that a send to one seat meets, in admission's
/// order; a guard it never meets at its admission, such as the line on a selection's size, or
/// one that bounds wakes, is left out, and so is a clause that gates the act, whatever its name,
/// which `rules::gate` reads (§5).
///
/// # Errors
///
/// [`NotBuilt`] for a clause that is none of the grammar's guards and gates nothing: a rule that
/// may match a send.
pub fn met(clauses: &[Clause]) -> Result<Vec<Guard>, NotBuilt> {
    let mut held = Vec::new();
    for clause in clauses {
        match &clause.gate {
            Some(Gate::Approval(_)) => continue,
            None => {}
        }
        held.push(Guard::of(clause).ok_or(NotBuilt("a rule that may match a send"))?);
    }
    Ok(SEND
        .into_iter()
        .filter(|guard| held.contains(guard))
        .collect())
}

/// Returns why a guard in force with a line stops a send to one seat as not built, or none for
/// the repeats guard, which is built.
#[must_use]
pub const fn not_built(guard: Guard) -> Option<NotBuilt> {
    match guard {
        Guard::Repeats => None,
        Guard::Hops => Some(NotBuilt("the guard on hops, with a line")),
        Guard::Rate => Some(NotBuilt("the rate, with a line")),
        Guard::Burst => Some(NotBuilt("the burst, with a line")),
        Guard::Pair => Some(NotBuilt("the limit for a pair, with a line")),
        Guard::Unattended | Guard::Gated | Guard::Share => {
            Some(NotBuilt("the caps on open tasks, with a line"))
        }
        Guard::Selections
        | Guard::Showings
        | Guard::Releases
        | Guard::Turns
        | Guard::Unfetched
        | Guard::Wakes
        | Guard::Fold
        | Guard::WakesShare
        | Guard::SpendOnWakes => Some(NotBuilt("a guard a send does not meet")),
    }
}

/// The measure the repeats guard counts in (§6.7).
#[must_use]
pub fn repeats() -> Measure {
    measure(Guard::Repeats)
}

/// The measure over live facts a guard counts in, by its name (§1.4, §6.7).
fn measure(guard: Guard) -> Measure {
    Measure {
        name: Name(guard.name().into()),
    }
}

/// Returns each group a task counts in, with what it counts there once and since when (§1.4,
/// §6.7): while it is unattended, in `unattended` at its address and, where its sender is a seat
/// and `message` is its message, in `repeats` by [`group`], its message once whatever its copies;
/// while it reads as gated, in `gated` at its address. Each count runs since it started.
#[must_use]
pub fn counts(task: &Task, message: Option<&Message>) -> Vec<Counts> {
    let envelope = task::envelope(task);
    let to = task::to(task);
    let since = envelope.lifetime.started;
    let at = |guard: Guard, once: &Id| Counts {
        measure: measure(guard),
        group: vec![Grouped::Party(Party::Seat(to.clone()))],
        once: once.clone(),
        since,
    };
    let mut counts = Vec::new();
    if task::unattended(task) {
        counts.push(at(Guard::Unattended, task::id(task)));
        let said = message.filter(|message| message.id == *task::message(task));
        if let (Some(Party::Seat(from)), Some(message)) = (task::sender(envelope), said) {
            let about = envelope.about.as_ref().map(|about| &about.fact);
            counts.push(Counts {
                measure: repeats(),
                group: group(from, to, &message.content, about),
                once: message.id.clone(),
                since,
            });
        }
    }
    if task::position(task) == Position::Gated {
        counts.push(at(Guard::Gated, task::id(task)));
    }
    counts
}

/// Returns each group a gated act that waits at its gate counts in (§5, §6.7): where its author
/// acts as a seat, in `repeats` by [`group`] about nothing, itself once, since its admission.
#[must_use]
pub fn counts_waiting(waiting: &Waiting) -> Vec<Counts> {
    let Opens::Send(send) = &waiting.opens;
    match &waiting.author {
        Author::Principal {
            principal: _,
            seat,
            capacity: _,
            chain: _,
        } => vec![Counts {
            measure: repeats(),
            group: group(seat, &send.to, &send.content, None),
            once: waiting.id.clone(),
            since: waiting.admitted,
        }],
        Author::Owner(_) | Author::Plane(_) => Vec::new(),
    }
}

/// Returns the group a message counts in for the repeats guard (§6.7): from the seat it is
/// made as, to its address, with the digest of its content, about what it is about.
#[must_use]
pub fn group(from: &Seat, to: &Seat, content: &Digest, about: Option<&Id>) -> Vec<Grouped> {
    vec![
        Grouped::Party(Party::Seat(from.clone())),
        Grouped::Party(Party::Seat(to.clone())),
        Grouped::Digest(content.clone()),
        Grouped::About(about.cloned()),
    ]
}

/// Returns whether a send is past the repeats guard: its number is 0 and it counts without the
/// act, so a send is past it when one such message already counts (§6.7).
#[must_use]
pub const fn past(counted: i64) -> bool {
    counted > 0
}

/// How many seats one selection may name: the grammar's default line, which the kernel holds as
/// its own (§6.7).
pub const SELECTIONS: usize = 10_000;

/// Returns whether a selection of `seats` is past the line on a selection's size, and so refused
/// whole (§6.7).
#[must_use]
pub const fn past_selections(seats: usize) -> bool {
    seats > SELECTIONS
}
