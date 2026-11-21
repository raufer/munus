// SPDX-License-Identifier: Apache-2.0
//! The take of a seat (§3.1, §3.3): who may take it, whether a place is free, and the hold it
//! begins, a registration in its taker's own name or a binding made as a seat.

use crate::shape::ledger::{Bookmark, Generation, Id, Time};
use crate::shape::parties::Principal;
use crate::shape::seats::{Eligible, Hold, Holder, Live, Region, Role, Seat, Token};

/// A `take` of a seat (§3.1, §7): a registration, where the seat is an agent's and the take is
/// made in its taker's own name; a binding, where it is made as an agent's seat.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Take {
    /// The seat it takes.
    pub seat: Seat,
}

/// Whether a principal may take a role's seat (§3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum May {
    /// It may.
    Take,
    /// It may where the seat is offered to it by `assign`.
    IfOffered,
    /// It may not.
    Not,
}

/// Returns whether `principal` may take a seat of `role` (§3.2): any principal, those the role
/// names, or, for an agent's default, its declarer, and a principal it is offered to.
#[must_use]
pub fn may(role: &Role, principal: &Principal) -> May {
    match &role.eligible {
        Eligible::Any => May::Take,
        Eligible::Declarer if role.declarer == *principal => May::Take,
        Eligible::Declarer => May::IfOffered,
        Eligible::Principals(principals) if principals.contains(principal) => May::Take,
        Eligible::Principals(_) => May::Not,
    }
}

/// Returns the units that the live holds of `holders` take.
#[must_use]
pub fn units(holders: &[Hold]) -> u32 {
    holders
        .iter()
        .map(|hold| match hold {
            Hold::Live(live) => live.units,
            Hold::Ended(_) => 0,
        })
        .sum()
}

/// Returns whether a take of `units` more units brings no seat of `role` that `holders` cover
/// past the upper end of its `places` (§3.3, rule 2).
#[must_use]
pub fn free(role: &Role, holders: &[Hold], more: u32) -> bool {
    role.places
        .upper
        .is_none_or(|upper| units(holders).saturating_add(more) <= upper)
}

/// Returns whether a hold of `role` is of one place when it begins: the upper end of the
/// `places` in force then is 1 (§3.3, rule 3; P1).
#[must_use]
pub const fn one_place(role: &Role) -> bool {
    matches!(role.places.upper, Some(1))
}

/// Returns the hold of one unit that a take of `seat` begins for `holder`, a registration for a
/// principal and a binding for a seat: its generation is one more than the holds begun at the
/// seat (§3.3, rule 3), and its token the space's generation with, for a hold of one place, the
/// revision of the take's entry, `at`.
#[must_use]
pub fn begun(
    id: Id,
    holder: Holder,
    seat: Seat,
    role: &Role,
    begun_before: u64,
    at: Bookmark,
    now: Time,
) -> Hold {
    Hold::Live(Live {
        id,
        holder,
        region: Region::Seat(seat),
        units: 1,
        generation: Generation(begun_before.saturating_add(1)),
        token: Token {
            generation: at.generation,
            revision: one_place(role).then_some(at.revision),
        },
        began: now,
        renewed: now,
        source: None,
    })
}
