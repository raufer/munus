// SPDX-License-Identifier: Apache-2.0
//! The machine (§8): a refusal, the plane's reactions, what a reader sees, and the wake.

use alloc::string::String;
use alloc::vec::Vec;

use crate::shape::ledger::{Id, Name, Revision};
use crate::shape::parties::Party;
use crate::shape::seats::Seat;

/// What admission returns for an act it did not admit: the code, the rule, and the nearest
/// valid values where a lookup missed (§8.1). It makes no entry (§1.1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Refusal {
    /// The code.
    pub code: Name,
    /// The rule that refused, where one did.
    pub rule: Option<Name>,
    /// The nearest valid values, where a lookup missed.
    pub nearest: Vec<Name>,
}

/// A reaction of the plane, the courier's closed sum (§8.2). Each is the plane's own entry,
/// and records when it was due.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reaction {
    /// Hand a task at a door.
    Hand,
    /// Wake what runs at a door.
    Wake,
    /// Let a gated act pass.
    Pass,
    /// End a fact at its deadline.
    Deadline,
    /// End a fact at its lease.
    Lease,
    /// End a fact at its term.
    Term,
    /// End a fact at the end of its source.
    Source,
    /// Close a set whose line is met.
    Close,
    /// Take a task back.
    TakeBack,
    /// Set a task aside, where its lines say so.
    SetAside,
    /// Apply a default that was declared in advance.
    Default,
    /// Record a breach.
    Breach,
    /// Change a status.
    Status,
    /// Reveal.
    Reveal,
}

/// **grade**: how much of a fact a reader sees (§8.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Grade {
    /// That it exists.
    Existence,
    /// Its envelope.
    Envelope,
    /// Its content.
    Content,
}

/// **audience**: the parties that may see a fact beyond its stakeholders, with a grade and a
/// timing (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Audience {
    /// The parties.
    pub parties: Vec<Party>,
    /// The grade they see it at.
    pub grade: Grade,
    /// As of now, or frozen at a revision.
    pub timing: Timing,
}

/// When an audience sees a fact as of (§12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Timing {
    /// As of now.
    Now,
    /// Frozen at the revision that recorded it.
    Frozen(Revision),
}

/// **stakeholders**: the parties that a fact's envelope names (§12, §8.3). They always see
/// its envelope.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Stakeholders(pub Vec<Party>);

/// **subscription**: a standing request to be told of facts that match a filter, within the
/// subscriber's own projection (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Subscription {
    /// The subscriber.
    pub subscriber: Seat,
    /// The filter, as it was declared.
    pub filter: String,
}

/// **wake**: to start whatever runs at an address, so that it takes a turn (§12, §8.4,
/// rule 7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Wake {
    /// The wake's id, which every call of it names.
    pub id: Id,
    /// The address.
    pub address: Seat,
    /// The attempt.
    pub attempt: u32,
}

/// **effector**: an address whose door performs an effect outside the ledger, once, under the
/// id of the task it was sent (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Effector(pub Seat);
