// SPDX-License-Identifier: Apache-2.0
//! State (§1): the space and its ledger, entries, facts, signals, measures and meters.

use alloc::string::String;
use alloc::vec::Vec;

use crate::shape::act::Act;
use crate::shape::parties::{Author, Party};
use crate::shape::saying::Message;
use crate::shape::seats::{Hold, Role};
use crate::shape::task::Task;

/// A name: a declared name (§6.6), a role's, a key, a turn's, a principal's opaque name (§2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name(pub String);

/// The unit of order, atomicity, uniqueness and failure, with one ledger (§1.1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Space(pub Name);

/// A generation: the space's (§1.1), a fact's (§1.2) or a hold's (§3.3, rule 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Generation(pub u64);

/// An entry's place in the order, within one generation of the space (§1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Revision(pub u64);

/// The ledger's time, in seconds: an instant, or a length of time (§1.1, §5). The kernel is
/// given it in each call, and has no clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Time(pub u64);

/// An id: an act's, which its author's client made before it sent the act, scoped to its
/// author (§9, clause 3); a fact's, which outlives the fact (§9, clause 3); or a reaction's,
/// derived from its parts (§8.2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub String);

/// A digest, which the kernel compares and never makes (§1.1, §9, clause 3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Digest(pub String);

/// **bookmark**: what a reader holds in place of a revision, opaque outside the plane (§1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Bookmark {
    /// The space's generation.
    pub generation: Generation,
    /// The revision within it.
    pub revision: Revision,
}

/// One entry of the ledger: one admitted act, one gated act, or one reaction of the plane
/// (§1.1). An entry never changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The space's own generation.
    pub generation: Generation,
    /// Its place in the order.
    pub revision: Revision,
    /// The ledger's time.
    pub time: Time,
    /// The principal, the seat it acted as and the capacity it named; or the plane.
    pub author: Author,
    /// The act: one of the closed set of acts, or a reaction of the plane.
    pub act: Act,
    /// What its author stated.
    pub declared: crate::shape::envelope::Declared,
    /// The id its author's client made, or the reaction's derived id.
    pub id: Id,
    /// The digest of the act (§9, clause 3).
    pub digest: Digest,
    /// Admitted or gated; applied, for a reaction.
    pub outcome: Outcome,
    /// Every fact the entry made or changed.
    pub effects: Vec<Effect>,
}

/// An entry's outcome (§1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Outcome {
    /// An act admitted, in effect from its entry.
    Admitted,
    /// An act gated: recorded, and not in effect (§5).
    Gated,
    /// A reaction of the plane, applied.
    Applied {
        /// The time at which it was due.
        due: Time,
    },
}

/// A fact that an entry made or changed (§1.1). A struct, so that what an effect records of
/// its fact can grow without changing what holds effects.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Effect {
    /// The fact.
    pub fact: Id,
}

impl From<Id> for Effect {
    fn from(fact: Id) -> Self {
        Self { fact }
    }
}

/// What a runtime tells the plane that moves a time, a count or a cursor and changes no fact
/// (§1.3). The five complete the set of acts (§7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Signal {
    /// A heartbeat: a registration's presence (§3.2).
    Heartbeat,
    /// Progress.
    Progress,
    /// A cursor: taken through, or shown through (§4.6).
    Cursor,
    /// A pull: the tasks a turn fetches as it opens (§4.6).
    Pull,
    /// A wait: asks to be served the ending of a message, a task or a set.
    Wait,
}

/// A fact at the value a verdict gives it, put whole (§1.2, §8.1, step 6): what a step makes or
/// moves, so that what applies a verdict computes nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact {
    /// A role's declaration, a declared name (§3.2, §6.6).
    Role(Role),
    /// A hold of a seat (§3.3).
    Hold(Hold),
    /// A message (§4.1).
    Message(Message),
    /// A task (§4.2).
    Task(Task),
}

/// A value a measure groups or selects by, as a guard's sentence names it (§1.4, §6.7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Grouped {
    /// A party: the repeats guard counts what is sent "from the same seat to the same address"
    /// (§6.7).
    Party(Party),
    /// A content's digest: two messages say the same "when their contents have the same digest"
    /// (§6.7).
    Digest(Digest),
    /// What a message is about: the same thing when "they are `about` the same fact, or both
    /// about none" (§6.7).
    About(Option<Id>),
}

/// A number the plane keeps about the record, a declared name of a closed list (§1.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Measure {
    /// Its declared name.
    pub name: Name,
}

/// A named unit of cost: `money`, `tokens`, or a declared name (§1.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Meter(pub Name);

/// An amount on a meter (§1.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Amount(pub i64);

/// **budget**: an allotment that acts draw down, never passed on larger than it was (§12,
/// §1.5). On a meter, a task carries one, with the task it was drawn on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Budget {
    /// The meter.
    pub meter: Meter,
    /// The amount allotted.
    pub amount: Amount,
    /// The task it was drawn on, or none where nothing above carried one.
    pub drawn_on: Option<Id>,
}

/// **legal hold**: an owner's instruction that named evidence be kept past the life its kind
/// declares (§9, clause 10).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LegalHold {
    /// The evidence it keeps.
    pub evidence: Vec<Id>,
}
