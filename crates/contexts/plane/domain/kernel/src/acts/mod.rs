// SPDX-License-Identifier: Apache-2.0
//! The acts as their authors make them (§7): who acts, as which seat, and what each states.
//!
//! An act is made with a credential, as a seat its principal attends or, for the scope's owner,
//! as none, in a capacity it names, under the id its client made and the digest of what it says
//! (§2, §8.1, §9, clause 3). What it states is one case for each act the kernel takes; each
//! case's fields are its section's: a `take`'s in `seats`, a `send`'s in `saying`, a `rule`'s
//! in [`rule`]. A word that acts on more than one kind of thing names its target as a closed
//! sum: [`Taking`], [`Releasing`], [`Revoking`].

pub mod rule;

use alloc::vec;

use crate::saying::send::Send;
use crate::seats::end::{Release, Revoke};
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
    /// A `take`, of what it names.
    Take(Taking),
    /// A `send` to one seat.
    Send(Send),
    /// A `release`, of what it names.
    Release(Releasing),
    /// A `revoke`, of what it names.
    Revoke(Revoking),
}

/// What a `take` takes, a closed sum of its targets (§3.3, §4.4, §7): a word that acts on more
/// than one kind of thing names its target. The kernel takes a seat alone so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Taking {
    /// A seat, in its taker's own name or as a seat it attends.
    Seat(Take),
}

/// What a `release` releases, a closed sum of its targets (§3.3, rule 4; §4.4; §7): a word that
/// acts on more than one kind of thing names its target. The kernel releases a hold alone so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Releasing {
    /// A hold, by the holder it covers or the seat that holds it.
    Hold(Release),
}

/// What a `revoke` revokes, a closed sum of its targets (§3.3, rule 4; §7; §10): a word that acts
/// on more than one kind of thing names its target. The kernel revokes a hold alone so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Revoking {
    /// A hold, by a party with the power.
    Hold(Revoke),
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
            Self::Take(Taking::Seat(take)) => vec![
                Said::Name(take.seat.role.clone()),
                Said::Name(take.seat.point.clone()),
            ],
            Self::Send(send) => vec![Said::Seat(send.to.clone())],
            Self::Release(Releasing::Hold(_)) => vec![Said::Name(Name("released".into()))],
            Self::Revoke(Revoking::Hold(_)) => vec![Said::Name(Name("revoked".into()))],
        };
        Declared {
            said,
            ..Declared::default()
        }
    }
}
