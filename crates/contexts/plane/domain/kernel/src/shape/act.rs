// SPDX-License-Identifier: Apache-2.0
//! The acts (§7), and a gated act in its position (§5). What each act requires and does is
//! no part of the nouns.

use crate::shape::ledger::{Digest, Id, Name, Time};
use crate::shape::machine::{Reaction, Refusal};
use crate::shape::parties::Principal;
use crate::shape::seats::Seat;

/// An act of the closed set (§7), as an entry names it; what its author stated is the entry's
/// `declared`. The five signals complete the set, and make no entry (§1.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Act {
    /// Begins a hold or takes a task: `register`, `claim take` and `seat take` are this one act.
    Take,
    /// Offers what its holder holds to a successor.
    Hand,
    /// Says a message, opening a task at each address it is to.
    Send,
    /// Puts a question to an expected set, closed by a line.
    Ask,
    /// Opens a task its author owes, taken on from the start.
    Promise,
    /// Offers a task under a power, or offers again one set aside.
    Assign,
    /// Changes what a task declares.
    Amend,
    /// Ends a hold, or gives a task back, by its holder.
    Release,
    /// Ends a task as refused, by the seat addressed.
    Refuse,
    /// A joined message that also discharges.
    Answer,
    /// Files a report about its author's own work.
    Report,
    /// A runtime's end of a turn, naming it.
    Attend,
    /// Ends a task, by the party it is owed to.
    Cancel,
    /// Ends a hold, a grant or a gated act, by an authority, with its ground.
    Revoke,
    /// Says one message, read by revision.
    Post,
    /// Records an outcome, under the power to witness it.
    Witness,
    /// Confirms a plan of its author's own.
    Apply,
    /// Leaves a subscription.
    Watch,
    /// Changes the rules.
    Rule,
    /// Passes a power or a read grade on.
    Grant,
    /// Opens an enactment of a protocol under a key.
    Open,
    /// Removes content, and leaves the entry.
    Redact,
    /// A reaction of the plane, which enters admission as the plane's act (§2, §8.2).
    Reaction(Reaction),
}

/// A gated act, in its position (§5): recorded, and not in effect until it passes. It takes
/// effect at most once, and never after it expires.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Gated {
    /// It waits at its gate.
    Waiting(Waiting),
    /// It passed, and took effect.
    Passed(Passed),
    /// It ended without passing.
    Ended(Ended),
}

/// A gated act that waits (§5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Waiting {
    /// Its author's principal.
    pub principal: Principal,
    /// The seat its author acted as.
    pub seat: Seat,
    /// Its id.
    pub id: Id,
    /// The act.
    pub act: Act,
    /// The act's digest.
    pub digest: Digest,
    /// What it waits for.
    pub waits: Waits,
    /// When it expires.
    pub expires: Time,
}

/// A gated act that passed (§5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Passed {
    /// Its author's principal.
    pub principal: Principal,
    /// The seat its author acted as.
    pub seat: Seat,
    /// Its id.
    pub id: Id,
    /// The act.
    pub act: Act,
    /// The act's digest.
    pub digest: Digest,
    /// When it passed.
    pub passed: Time,
}

/// A gated act that ended without passing (§5); its author is told.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ended {
    /// Its author's principal.
    pub principal: Principal,
    /// The seat its author acted as.
    pub seat: Seat,
    /// Its id.
    pub id: Id,
    /// The act.
    pub act: Act,
    /// The act's digest.
    pub digest: Digest,
    /// When it ended.
    pub ended: Time,
    /// How it ended.
    pub ending: Ending,
}

/// What a gated act waits for (§5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Waits {
    /// A line of a rule that gates, by the clause.
    Rule(Name),
    /// `--not-before <time>`.
    NotBefore(Time),
    /// `--after <condition>`, by the condition.
    After(Name),
    /// `--plan`: its author's own `--apply` of the same digest.
    Plan,
}

/// How a gated act ended without passing (§5, §6.4, §4.7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ending {
    /// A check failed when it was read again at its pass.
    Refused(Refusal),
    /// It expired.
    Expired,
    /// A `revoke` named it, its author's own included.
    Revoke,
    /// A default of `stop` ended it.
    Stop,
}
