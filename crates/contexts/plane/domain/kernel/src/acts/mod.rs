// SPDX-License-Identifier: Apache-2.0
//! The acts as their authors make them (§7): who acts, as which seat, and what each states.
//!
//! An act is made with a credential, as a seat its principal attends or, for the scope's owner,
//! as none, in a capacity it names, under the id its client made and the digest of what it says
//! (§2, §8.1, §9, clause 3). What it states is one case for each act the kernel takes; each
//! case's fields are its section's: a `take`'s in `seats`, a `send`'s in `saying`, a `rule`'s
//! in [`rule`]. A `release` and a `revoke` each name what they end as a closed sum, [`release`]
//! and [`revoke`], since what they may end belongs to more than one section.

pub mod release;
pub mod revoke;
pub mod rule;

use alloc::vec;

use crate::saying::send::Send;
use crate::seats::take::Take;
use crate::shape::act::Act;
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Digest, Id, Name, Space};
use crate::shape::parties::{Capacity, Credential};
use crate::shape::seats::Seat;

/// An act as its author made it (§7, §8.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// The credential it was made with, which the identity seam authenticates (§8.1, step 1).
    pub credential: Credential,
    /// The space it is made in.
    pub space: Space,
    /// The seat it is made as; none for the scope's owner, and for an act that names none.
    pub seat: Option<Seat>,
    /// The capacity it names, where it names one (§2).
    pub capacity: Option<Capacity>,
    /// The id its author's client made (§9, clause 3).
    pub id: Id,
    /// The digest of the act, which binds the id (§9, clause 3).
    pub digest: Digest,
    /// What it states.
    pub stated: Stated,
}

/// What an act states, one case for each act the kernel takes; closed (§7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stated {
    /// A `rule`.
    Rule(rule::Rule),
    /// A `take` of a seat in its taker's own name.
    Take(Take),
    /// A `send` to one seat.
    Send(Send),
    /// A `release`, by the holder of what it ends.
    Release(release::Release),
    /// A `revoke`, by a party with the power, with its ground.
    Revoke(revoke::Revoke),
}

impl Stated {
    /// Returns the act's word of §7's closed set.
    #[must_use]
    pub const fn act(&self) -> Act {
        match self {
            Self::Rule(_) => Act::Rule,
            Self::Take(_) => Act::Take,
            Self::Send(_) => Act::Send,
            Self::Release(_) => Act::Release,
            Self::Revoke(_) => Act::Revoke,
        }
    }

    /// Returns what the act's entry records of what it stated (§1.1): a role's name for a
    /// `rule` that declares it, a seat's role and point for a `take`, the address for a `send`,
    /// and how a hold ended for a `release` and a `revoke` of one (§1.1's table).
    #[must_use]
    pub fn declared(&self) -> Declared {
        let said = match self {
            Self::Rule(rule::Rule::Role {
                name,
                declaration: _,
            }) => vec![Said::Name(name.clone())],
            Self::Take(take) => vec![
                Said::Name(take.seat.role.clone()),
                Said::Name(take.seat.point.clone()),
            ],
            Self::Send(send) => vec![Said::Seat(send.to.clone())],
            Self::Release(release::Release::Hold(_)) => vec![Said::Name(Name("released".into()))],
            Self::Revoke(revoke::Revoke::Hold { hold: _, ground: _ }) => {
                vec![Said::Name(Name("revoked".into()))]
            }
        };
        Declared {
            said,
            ..Declared::default()
        }
    }
}
