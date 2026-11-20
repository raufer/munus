// SPDX-License-Identifier: Apache-2.0
//! Saying (§4.1, §4.7): the message, and a set of copies or an ask with its tally.

use alloc::string::String;
use alloc::vec::Vec;

use crate::shape::envelope::Envelope;
use crate::shape::ledger::{Digest, Id, Name, Time};
use crate::shape::parties::Party;
use crate::shape::seats::Seat;

/// What one party says to another, on its author's own word, written once (§4.1). It has no
/// custodian, no position, no deadline and no ending.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Message {
    /// The message's id.
    pub id: Id,
    /// Its envelope.
    pub envelope: Envelope,
    /// The party it is to.
    pub to: Party,
    /// Its thread: a key.
    pub thread: Name,
    /// Its synopsis, where it has one.
    pub synopsis: Option<Synopsis>,
    /// The digest of its content, which the plane never interprets.
    pub content: Digest,
}

/// The one part of a fact's content with a fixed shape (§1.2). No rule, measure, order or
/// view reads it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Synopsis {
    /// A question.
    pub question: String,
    /// A summary.
    pub summary: String,
    /// Guidance.
    pub guidance: String,
    /// The names of the entities it concerns.
    pub entities: Vec<Name>,
}

/// How a set of copies closes: one of five named closing rules (§4.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Line {
    /// One.
    One,
    /// `k` of the copies.
    KOfN(u32),
    /// More than half of the copies, or of an ask's expected set.
    Majority,
    /// All of them.
    All,
    /// No number: the set runs to its deadline.
    None,
}

/// What a close does to the copies still open (§4.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rest {
    /// It ends them; the default.
    Cancel,
    /// It leaves each to an ending of its own.
    Detach,
}

/// What is shown before the close (§4.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reveal {
    /// Everything.
    Open,
    /// The answers are sealed.
    Sealed,
    /// The tally alone.
    Tally,
}

/// One more task that the plane holds for a set of copies or an ask, closed once (§4.7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Set {
    /// The set's id.
    pub id: Id,
    /// Its root: the message with several copies, or the ask.
    pub root: Id,
    /// How it closes.
    pub line: Line,
    /// What its close does to copies still open.
    pub rest: Rest,
    /// What is shown before its close.
    pub reveal: Reveal,
    /// Its deadline, every copy's.
    pub deadline: Time,
    /// Its tally.
    pub tally: Tally,
}

/// **tally**: the view over a set: its expected members, what was counted, and what was not
/// (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tally {
    /// The expected members.
    pub expected: Vec<Seat>,
    /// What was counted.
    pub counted: Vec<Id>,
    /// What was not.
    pub not_counted: Vec<Id>,
}

/// **sealed**: of an answer, at the grade of existence for everyone but its author, until
/// its set closes (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sealed {
    /// The answer.
    pub answer: Id,
    /// The set whose close unseals it.
    pub set: Id,
}
