// SPDX-License-Identifier: Apache-2.0
//! Saying (§4.1, §4.7): the message, and a set of copies or an ask, in its position, with its
//! tally.

use alloc::string::String;
use alloc::vec::Vec;

use crate::shape::envelope::Envelope;
use crate::shape::ledger::{Digest, Id, Name, Time};
use crate::shape::parties::{Party, Principal};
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

/// What follows for an act gated after a set's close where the set ends `refused` or `expired`
/// (§4.7): a set's default, `stop` unless its sender states another. The specification's word with
/// its owner's, so that no trait of the language is shadowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SetDefault {
    /// The act ends; the default.
    Stop,
    /// The act passes.
    Proceed,
    /// The same ask is put to the next party of its escalation; for a set of copies, which has
    /// none, it reads as `stop`.
    Escalate,
}

/// One more task that the plane holds for copies under a line, or for an ask, in its position
/// (§4.7): open until the plane closes it, once.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Set {
    /// It has not closed.
    Open(Open),
    /// It has closed, and its sender was told its one ending.
    Closed(Closed),
}

/// A set that has not closed (§4.7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Open {
    /// The set's id.
    pub id: Id,
    /// Its root: the message whose copies it holds.
    pub root: Id,
    /// The seat its send was made as, told its one ending.
    pub sender: Seat,
    /// The principal that sent it, to whom it is owed: only it cancels the set.
    pub principal: Principal,
    /// How it closes.
    pub line: Line,
    /// What its close does to the copies still open.
    pub rest: Rest,
    /// What follows for an act gated after its close, where it ends `refused` or `expired`.
    pub default: SetDefault,
    /// Its deadline, every copy's.
    pub deadline: Time,
    /// Its copies, in the order its send opened them.
    pub copies: Vec<Id>,
    /// What was served to it, and what counted.
    pub tally: Tally,
}

/// A set that has closed, once (§4.7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Closed {
    /// The set's id.
    pub id: Id,
    /// Its root.
    pub root: Id,
    /// The seat its send was made as.
    pub sender: Seat,
    /// The principal that sent it.
    pub principal: Principal,
    /// How it closed.
    pub line: Line,
    /// What its close did to the copies still open.
    pub rest: Rest,
    /// Its default.
    pub default: SetDefault,
    /// Its deadline.
    pub deadline: Time,
    /// Its copies.
    pub copies: Vec<Id>,
    /// What was served to it, before its close and after; what counted, as it stood at its close.
    pub tally: Tally,
    /// When it closed.
    pub ended: Time,
    /// How it ended.
    pub ending: Ending,
}

/// How a set ended, with its detail (§4.5, §4.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ending {
    /// Its line was met: the detail `line met`.
    Completed,
    /// Every copy ended and its line was not met: the reason `failed`, and its default the detail.
    Refused(SetDefault),
    /// Its deadline passed: its default the detail.
    Expired(SetDefault),
    /// Its sender canceled its root: no detail.
    Canceled,
}

/// A set's tally (§4.6, §4.7): what was served to it, which is its head, what counted towards its
/// line, and the answers that came after a copy ended.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tally {
    /// Each copy whose ending was served to the set, in the order served: the set's head, whose
    /// one word is `ending`.
    pub served: Vec<Id>,
    /// What counted towards its line, in the order counted; it stands as it was at the close.
    pub counted: Counted,
    /// The principal of each answer of a copy that had ended, which counts for nothing, in order.
    pub late: Vec<Principal>,
}

/// What a line counts (§4.7): the copies completed by an answer, a report or attention, each for a
/// distinct principal among the copies at one seat, and the copies at different addresses each on
/// its own. Which of the two a set counts is fixed when it opens.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Counted {
    /// Copies at one seat: each distinct principal that held one to its end.
    Principals(Vec<Principal>),
    /// Copies at the addresses of a selection: each address apart, with the principal that held
    /// its copy to its end.
    Addresses(Vec<(Seat, Principal)>),
}

impl Default for Counted {
    /// Returns the count of copies at one seat, with nothing counted: what a set opens with unless
    /// its copies are at the addresses of a selection.
    fn default() -> Self {
        Self::Principals(Vec::new())
    }
}
