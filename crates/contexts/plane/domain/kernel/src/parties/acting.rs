// SPDX-License-Identifier: Apache-2.0
//! The seat an act is made as (§2): a principal acts as a seat that it attends, always an agent's,
//! and never in its own name.
//!
//! It attends a seat while it holds a live registration of that seat, or of a region of its role
//! that covers it. The one question `kind::Chain` answers that registration, so an author is made
//! only from it: an [`Attending`] cannot stand for a seat its principal does not attend. A principal
//! registers only an agent's seat (§3.1), so the seat it attends is an agent's.

use alloc::vec::Vec;

use crate::parties::capacity::InCapacity;
use crate::shape::ask::{Fault, NotBuilt, Stop};
use crate::shape::parties::{Author, Chain, Principal};
use crate::shape::seats::{Holder, Live, Region, Seat};

/// An author that attends the seat it acts as, by a live registration of it (§2): its principal,
/// that seat, and the chain of holds found there. Only [`attending`] makes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attending<'a> {
    principal: &'a Principal,
    seat: &'a Seat,
    chain: &'a Chain,
}

/// Returns the author that `principal` is as `seat`, by the chain the one question found there;
/// none where it holds no live registration of the seat, and the act is refused `not_holder`
/// (§2, §8.1, step 3).
///
/// # Errors
///
/// [`Stop::Fault`] for a chain whose registration is another's, or is of another seat;
/// [`Stop::NotBuilt`] for a registration of a region, which a role's `match` declares (§3.1).
pub fn attending<'a>(
    principal: &'a Principal,
    seat: &'a Seat,
    found: Option<&'a Chain>,
) -> Result<Option<Attending<'a>>, Stop> {
    let Some(chain) = found else {
        return Ok(None);
    };
    if chain.registration.holder != Holder::Principal(principal.clone()) {
        return Err(Stop::Fault(Fault(
            "a chain whose registration is another principal's",
        )));
    }
    let Region::Seat(registered) = &chain.registration.region else {
        return Err(Stop::NotBuilt(NotBuilt(
            "attending a seat by a registration of a region",
        )));
    };
    if registered != seat {
        return Err(Stop::Fault(Fault(
            "a chain whose registration is of another seat",
        )));
    }
    Ok(Some(Attending {
        principal,
        seat,
        chain,
    }))
}

impl<'a> Attending<'a> {
    /// Returns the principal that acts.
    #[must_use]
    pub const fn principal(&self) -> &'a Principal {
        self.principal
    }

    /// Returns the seat it acts as, an agent's.
    #[must_use]
    pub const fn seat(&self) -> &'a Seat {
        self.seat
    }

    /// Returns the chain of holds it acts under at that seat.
    #[must_use]
    pub const fn chain(&self) -> &'a Chain {
        self.chain
    }

    /// Returns the registration by which it attends the seat.
    #[must_use]
    pub const fn registration(&self) -> &'a Live {
        &self.chain.registration
    }

    /// Returns the author an entry records (§1.1): the principal, the seat it acted as and the
    /// capacity it named. The generation of each hold in its chain awaits the model, and is not
    /// recorded.
    #[must_use]
    pub fn author(&self, capacity: &InCapacity<'_>) -> Author {
        Author::Principal {
            principal: self.principal.clone(),
            seat: self.seat.clone(),
            capacity: capacity.named().cloned(),
            chain: Vec::new(),
        }
    }
}
