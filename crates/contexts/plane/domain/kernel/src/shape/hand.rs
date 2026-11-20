// SPDX-License-Identifier: Apache-2.0
//! The hand (§8.4): the plane's call at a door, which offers a task, in its position.

use crate::shape::ledger::{Id, Time};
use crate::shape::seats::Door;

/// **hand**: the plane's call at a door that offers a task, in its position: outstanding from
/// its call until it ends (§8.4, rule 4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Hand {
    /// Recorded, then called, and not yet ended.
    Outstanding(Outstanding),
    /// Ended, with its reply or when its wait ran out.
    Ended(Ended),
}

/// A hand that is outstanding (§8.4, rules 1 and 4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Outstanding {
    /// The hand's id.
    pub id: Id,
    /// The task it hands.
    pub task: Id,
    /// The door it was called at.
    pub door: Door,
    /// The attempt it belongs to.
    pub attempt: u32,
    /// Whether it carries the task's content.
    pub carries: Carries,
    /// The time by which a reply counts.
    pub counts_until: Time,
}

/// A hand that has ended (§8.4, rule 2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ended {
    /// The hand's id.
    pub id: Id,
    /// The task it handed.
    pub task: Id,
    /// The door it was called at.
    pub door: Door,
    /// The attempt it belonged to.
    pub attempt: u32,
    /// Whether it carried the task's content.
    pub carries: Carries,
    /// When it ended.
    pub ended: Time,
    /// The door's reply; none where its wait ran out, and the outcome is `unknown`.
    pub reply: Option<Reply>,
}

/// What a hand carries (§8.4, rules 1 and 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Carries {
    /// A bell: no content, only the hand, the task, its address and the attempt.
    Bell,
    /// A push: the task's content.
    Push,
}

/// A door's reply to a hand (§8.4, rule 2). Any other reply is no reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reply {
    /// The runtime has the task in hand: custody moves to it.
    Taken,
    /// The task ends as refused, with the reason `declined`.
    Refused,
    /// The agent is retired at that door, at the key the hand named.
    Gone,
}
