// SPDX-License-Identifier: Apache-2.0
//! The capacity an act names (§2; §8.1, step 5): a live hold of the seat it is made as, looked up
//! as it is named and never searched for, or refused with the values that were valid.
//!
//! The one question `kind::Chain` answers the binding that the capacity names beside the
//! registration, so the lookup reads nothing more. Where the seat holds no such live binding, the
//! act is refused `capacity_ended`, and [`valid`] gives each live hold the seat does hold, in the
//! form the capacity was named in: the author's own holds, which it may see (§8.1). A grant as a
//! capacity is not built.

use alloc::format;
use alloc::vec::Vec;

use crate::parties::acting::Attending;
use crate::seats::region;
use crate::shape::ask::{Fault, NotBuilt, Stop};
use crate::shape::ledger::Name;
use crate::shape::parties::Capacity;
use crate::shape::seats::{Hold, Holder, Live, Region, Seat};

/// What an act is made in beside the seat it acts as, once looked up (§2): that seat alone, or a
/// live binding that the seat holds, as the act named it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InCapacity<'a> {
    /// It names no capacity.
    Alone,
    /// It names a hold that its seat holds.
    Held {
        /// The capacity as the act named it.
        named: &'a Capacity,
        /// The binding it names.
        binding: &'a Live,
        /// The seat that binding covers.
        seat: &'a Seat,
    },
}

impl<'a> InCapacity<'a> {
    /// Returns the capacity as the act named it, where it named one.
    #[must_use]
    pub const fn named(&self) -> Option<&'a Capacity> {
        match self {
            Self::Alone => None,
            Self::Held {
                named,
                binding: _,
                seat: _,
            } => Some(*named),
        }
    }
}

/// Returns the capacity `named`, looked up in the chain found at the seat `attending` acts as:
/// none named, or the live binding of that seat that is the hold named or covers the seat named;
/// none where the seat holds no such binding, and the act is refused `capacity_ended` (§2;
/// §8.1, step 5).
///
/// # Errors
///
/// [`Stop::NotBuilt`] for a grant named as the capacity, and for a binding of a region named by
/// its id, which stands for no one seat;
/// [`Stop::Fault`] for a binding found that is not the seat's, or not the one named.
pub fn held<'a>(
    attending: &Attending<'a>,
    named: Option<&'a Capacity>,
) -> Result<Option<InCapacity<'a>>, Stop> {
    let Some(named) = named else {
        return Ok(Some(InCapacity::Alone));
    };
    if let Capacity::Grant(_) = named {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act in the capacity of a grant",
        )));
    }
    let Some(binding) = attending.chain().binding.as_ref() else {
        return Ok(None);
    };
    let seat = match (covered(&binding.region), named) {
        (Some(seat), _) | (None, Capacity::Seat(seat)) => seat,
        (None, Capacity::Hold(_) | Capacity::Grant(_)) => {
            return Err(Stop::NotBuilt(NotBuilt(
                "a capacity that is a binding of a region, named by its id",
            )));
        }
    };
    let fits = binding.holder == Holder::Seat(attending.seat().clone())
        && match named {
            Capacity::Hold(id) => binding.id == *id,
            Capacity::Seat(covered) => region::covers(&binding.region, covered),
            Capacity::Grant(_) => false,
        };
    if !fits {
        return Err(Stop::Fault(Fault(
            "a binding found that is not the capacity its seat names",
        )));
    }
    Ok(Some(InCapacity::Held {
        named,
        binding,
        seat,
    }))
}

/// Returns the capacity as the act wrote it, which a refusal's nearest values are found near: a
/// hold's or a grant's id, or a seat's address (§3.1).
#[must_use]
pub fn missed(named: &Capacity) -> Name {
    match named {
        Capacity::Hold(id) | Capacity::Grant(id) => Name(id.0.clone()),
        Capacity::Seat(seat) => address(seat),
    }
}

/// Returns what a capacity named as `named` could have named at `seat` (§2, §8.1): each live hold
/// among `held` that the seat holds, by its id where a hold was named and by the address of the
/// seat it covers where a seat was. Grants are not built, so none is valid in their place.
#[must_use]
pub fn valid(named: &Capacity, seat: &Seat, held: &[Hold]) -> Vec<Name> {
    let holder = Holder::Seat(seat.clone());
    held.iter()
        .filter_map(|hold| match hold {
            Hold::Live(live) if live.holder == holder => Some(live),
            Hold::Live(_) | Hold::Ended(_) => None,
        })
        .filter_map(|live| match named {
            Capacity::Hold(_) => Some(Name(live.id.0.clone())),
            Capacity::Seat(_) => covered(&live.region).map(address),
            Capacity::Grant(_) => None,
        })
        .collect()
}

/// Returns the one seat a region covers, where it is one seat.
const fn covered(region: &Region) -> Option<&Seat> {
    let Region::Seat(seat) = region else {
        return None;
    };
    Some(seat)
}

/// A seat's address, `<space>/<role>/<point>` (§3.1).
fn address(seat: &Seat) -> Name {
    Name(format!(
        "{}/{}/{}",
        seat.space.0.0, seat.role.0, seat.point.0
    ))
}
