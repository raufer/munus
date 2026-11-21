// SPDX-License-Identifier: Apache-2.0
//! What a seat and a hold read as (§3.1, §3.3): whether a seat is vacant, and the token each
//! principal acting under a hold shows.

use alloc::vec;
use alloc::vec::Vec;

use crate::seats::take::units;
use crate::shape::ask::NotBuilt;
use crate::shape::parties::Principal;
use crate::shape::seats::{Hold, Holder, Live, Region, Role, Token};

/// Returns whether a seat of `role` that `holders` cover reads as vacant: its live holds take
/// fewer units than the lower end of its `places` (§3.1). A seat whose `places` is `any` is
/// never vacant.
#[must_use]
pub fn vacant(role: &Role, holders: &[Hold]) -> bool {
    units(holders) < role.places.lower
}

/// Returns who holds a hold and the seats it covers, live or ended.
#[must_use]
pub const fn held(hold: &Hold) -> (&Holder, &Region) {
    match hold {
        Hold::Live(live) => (&live.holder, &live.region),
        Hold::Ended(ended) => (&ended.holder, &ended.region),
    }
}

/// Returns the token that each principal acting under a live hold shows (§3.3, rule 3): for a
/// registration, its principal's, which its take fixed.
///
/// # Errors
///
/// [`NotBuilt`] for a binding, whose token is that of the chain each principal acts under.
pub fn tokens(live: &Live) -> Result<Vec<(Principal, Token)>, NotBuilt> {
    match &live.holder {
        Holder::Principal(principal) => Ok(vec![(principal.clone(), live.token)]),
        Holder::Seat(_) => Err(NotBuilt("the tokens of a binding")),
    }
}
