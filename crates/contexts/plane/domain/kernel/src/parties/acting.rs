// SPDX-License-Identifier: Apache-2.0
//! The seat an act is made as (§2): a principal acts as a seat that it attends, always an agent's,
//! and never in its own name.
//!
//! It attends a seat while it holds a live registration of that seat, or of a region of its role
//! that covers it. The one question `kind::Chain` answers that registration, so an author is made
//! only from it: an [`Attending`] cannot stand for a seat its principal does not attend. A principal
//! registers only an agent's seat (§3.1), so the seat it attends is an agent's while its role's
//! seats are its keys; an act is made as one through [`made_as`], which stops where the role was
//! amended since to one whose seats parties hold.

use alloc::vec::Vec;

use crate::parties::capacity::InCapacity;
use crate::seats::region;
use crate::shape::ask::{Fault, NotBuilt, Stop};
use crate::shape::parties::{Author, Chain, Principal};
use crate::shape::seats::{Holder, Live, Role, Seat};

/// The words of an act made as a seat whose role's seats are no longer its keys.
const UNKEYED: &str = "an act made as a seat whose role's seats are no longer its keys, which the \
                       model writes in that seat's capacity, with no seat (§1.1, §2)";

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
/// (§2, §8.1, step 3). A reader, which writes no author, asks this; an act asks [`made_as`].
///
/// # Errors
///
/// [`Stop::Fault`] for a chain whose registration is another's, or covers no such seat.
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
    if !region::covers(&chain.registration.region, seat) {
        return Err(Stop::Fault(Fault(
            "a chain whose registration covers another seat",
        )));
    }
    Ok(Some(Attending {
        principal,
        seat,
        chain,
    }))
}

/// Returns the author of an act that `principal` makes as `seat`, by the chain the one question
/// found there, as [`attending`] does; `role` is the seat's role, where it is declared. Where its
/// seats are no longer its keys, amended since its principal registered the seat, the act stops:
/// a change to a role revokes nobody (§3.3), so its principal still attends the seat, and the
/// model writes such an act in that seat's capacity with no seat, the seat acted as being an
/// agent's (§1.1, §2), which an [`Author`] here cannot say.
///
/// # Errors
///
/// As [`attending`]; and [`Stop::NotBuilt`] for a seat it attends whose role's seats are no longer
/// its keys.
pub fn made_as<'a>(
    principal: &'a Principal,
    seat: &'a Seat,
    found: Option<&'a Chain>,
    role: Option<&Role>,
) -> Result<Option<Attending<'a>>, Stop> {
    let attending = attending(principal, seat, found)?;
    if attending.is_some() && role.is_some_and(|role| !role.keys) {
        return Err(Stop::NotBuilt(NotBuilt(UNKEYED)));
    }
    Ok(attending)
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
