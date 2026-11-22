// SPDX-License-Identifier: Apache-2.0
//! An offer of a seat by `assign` (§3.2; §3.3, rule 1; §7): the principal that declared its role,
//! or the scope's owner, offers a seat to a named principal, which may then take it, and nothing
//! moves until it does. The offer stands after its take: nothing in this version ends it.

use crate::shape::parties::Principal;
use crate::shape::seats::{Offer, Offeree, Offering, Seat};

/// An `assign` of a seat, as its author states it (§7): the seat, and the principal it is offered
/// to.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Assign {
    /// The seat offered.
    pub seat: Seat,
    /// The principal it is offered to.
    pub to: Principal,
}

/// Returns the offer of `seat` to `principal`, which is its own key: what an `assign` keeps, and
/// what a take by that principal of that seat looks for (§3.3, rule 1).
#[must_use]
pub fn of(seat: &Seat, principal: &Principal) -> Offer {
    Offer {
        to: Offeree::Principal(principal.clone()),
        of: Offering::Seat(seat.clone()),
    }
}
