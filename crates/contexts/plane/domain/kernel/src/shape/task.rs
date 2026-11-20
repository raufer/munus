// SPDX-License-Identifier: Apache-2.0
//! The task (§4.2 to §4.5): the one record of what is owed about a message, in its position.
//! `input-required` and `set aside` are read off other facts, and are no positions.

use crate::shape::envelope::Envelope;
use crate::shape::ledger::{Id, Time};
use crate::shape::parties::Runtime;
use crate::shape::seats::Seat;

/// A task, in its position (§4.5). It ends exactly once.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Task {
    /// It waits at a cap of its address (§6.7).
    Gated(Gated),
    /// The plane has it, whether or not the seat had taken it on before.
    Waiting(Waiting),
    /// A holder has it in hand, and nothing is owed yet.
    Taken(Taken),
    /// A holder has it, and the seat has taken it on.
    Working(Working),
    /// It has ended.
    Closed(Closed),
}

/// A task that waits at a cap of its address, and has not started (§6.7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Gated {
    /// The task's id.
    pub id: Id,
    /// Its envelope: its parties, its deadline, its typed fields as they are owed.
    pub envelope: Envelope,
    /// The message it is the copy of.
    pub message: Id,
    /// The address it is owed to.
    pub to: Seat,
}

/// A task the plane has (§4.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Waiting {
    /// The task's id.
    pub id: Id,
    /// Its envelope.
    pub envelope: Envelope,
    /// The message it is the copy of.
    pub message: Id,
    /// The address it is owed to.
    pub to: Seat,
    /// When the seat took it on, where it did before it returned to the seat (§4.2).
    pub taken_on: Option<Time>,
}

/// A task a holder has in hand, owing nothing yet (§4.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Taken {
    /// The task's id.
    pub id: Id,
    /// Its envelope.
    pub envelope: Envelope,
    /// The message it is the copy of.
    pub message: Id,
    /// The address it is owed to.
    pub to: Seat,
    /// Its custody.
    pub custody: Custody,
}

/// A task a holder has, which the seat has taken on (§4.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Working {
    /// The task's id.
    pub id: Id,
    /// Its envelope.
    pub envelope: Envelope,
    /// The message it is the copy of.
    pub message: Id,
    /// The address it is owed to.
    pub to: Seat,
    /// Its custody.
    pub custody: Custody,
    /// When the seat took it on.
    pub taken_on: Time,
}

/// A task that has ended (§4.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Closed {
    /// The task's id.
    pub id: Id,
    /// Its envelope.
    pub envelope: Envelope,
    /// The message it is the copy of.
    pub message: Id,
    /// The address it was owed to.
    pub to: Seat,
    /// When it ended.
    pub ended: Time,
    /// How it ended.
    pub ending: Ending,
}

/// Custody of a task: who holds it, under which hold, and its milestones (§3.1, §4.4, §4.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Custody {
    /// The custodian.
    pub custodian: Custodian,
    /// The hold it was taken under, which is the custody's source (§3.3, rule 5).
    pub source: Id,
    /// The first time the task was handed, taken and shown under this custody.
    pub milestones: Milestones,
}

/// Who holds custody of a task, other than the plane (§3.1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Custodian {
    /// At an agent's seat, the runtime that took it, at its incarnation, under the seat.
    Runtime(Runtime),
    /// At a seat that parties hold, the agent's seat of the holder that took it.
    Seat(Seat),
}

/// The first time a task was handed, taken and shown under one custody; none reads
/// `unknown` (§4.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Milestones {
    /// Handed.
    pub handed: Option<Time>,
    /// Taken.
    pub taken: Option<Time>,
    /// Shown.
    pub shown: Option<Time>,
}

/// How a task ended (§4.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ending {
    /// By its custodian.
    Completed(By),
    /// By the seat addressed, with a reason of one class.
    Refused(Reason),
    /// By the party it is owed to, or a party with the power.
    Canceled,
    /// By the clock: its deadline passed.
    Expired,
}

/// What completed a task (§4.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum By {
    /// `attend`: a turn that showed it ran to its end.
    Attention,
    /// An `answer`.
    Answer,
    /// A `report` of kind `completion`.
    Report,
}

/// The class of a refusal's reason, given by the seat addressed (§4.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reason {
    /// Declined.
    Declined,
    /// Failed.
    Failed,
    /// Gone.
    Gone,
}
