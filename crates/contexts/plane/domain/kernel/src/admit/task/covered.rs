// SPDX-License-Identifier: Apache-2.0
//! The holds by which a seat holds another (§3.1, §4.4): every live hold it holds whose region
//! covers that seat, a region's included. Each is brought up to date before anything rests on it
//! (§8.1, step 4), in the order of the takes that began them (§8.2), so that one past its lease or
//! term holds nothing, whatever the others give; the seat is held while any survives.

use alloc::vec::Vec;

use crate::admit::due::{self, Fallen};
use crate::seats::region;
use crate::shape::ask::{Fault, Round, Stop, kind};
use crate::shape::ledger::{Bookmark, Id, Time};
use crate::shape::seats::{Hold, Holder, Live, Region, Seat};

/// Returns every live hold that `seat` holds and whose region covers one of `tos`, in the order of
/// the takes that began them.
///
/// # Errors
///
/// [`Stop::Ask`] where the holds of the seat are not known; [`Stop::Fault`] for a hold answered as
/// the seat's that another holds, a fault of whoever answered.
pub fn covering<'r>(
    seat: &Seat,
    tos: &[&Seat],
    round: &mut Round<'r>,
) -> Result<Vec<&'r Live>, Stop> {
    let held = round.need::<kind::Held>(seat.clone())?;
    let holder = Holder::Seat(seat.clone());
    if held.iter().any(|hold| match hold {
        Hold::Live(live) => live.holder != holder,
        Hold::Ended(_) => false,
    }) {
        return Err(Stop::Fault(Fault(
            "a hold answered as a seat's that another holds",
        )));
    }
    let mut lives: Vec<&'r Live> = held
        .iter()
        .filter_map(|hold| match hold {
            Hold::Live(live) => Some(live),
            Hold::Ended(_) => None,
        })
        .filter(|live| tos.iter().any(|to| region::covers(&live.region, to)))
        .collect();
    lives.sort_by_key(|live| live.taken);
    Ok(lives)
}

/// Returns `fallen` once each of `lives` that it does not yet name is brought up to date, in their
/// order, its entries taking the places after those before them.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a hold of a role
/// that is not declared; as [`due::fallen`] for the rest.
pub fn brought(
    lives: &[&Live],
    mut fallen: Fallen,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Fallen, Stop> {
    for live in lives {
        if fallen.holds.iter().any(|hold| id(hold) == &live.id) {
            continue;
        }
        let Some(role) = round.need::<kind::Role>(region::of(&live.region).1.clone())? else {
            return Err(Stop::Fault(Fault("a hold of a role not declared")));
        };
        fallen = due::fallen(role, &[Hold::Live((*live).clone())], fallen, at, now, round)?;
    }
    Ok(fallen)
}

/// Returns the hold of `to` that an act is made under, among `lives` once `fallen` is recorded:
/// the one of exactly that seat, else the one taken first; none where none survives.
#[must_use]
pub fn chosen<'r>(lives: &[&'r Live], to: &Seat, fallen: &Fallen) -> Option<&'r Live> {
    let mut standing = lives
        .iter()
        .copied()
        .filter(|live| region::covers(&live.region, to) && !fallen.ended(&live.id));
    let first = standing.next()?;
    let exact = Region::Seat(to.clone());
    Some(
        core::iter::once(first)
            .chain(standing)
            .find(|live| live.region == exact)
            .unwrap_or(first),
    )
}

/// Returns the id of `hold`.
const fn id(hold: &Hold) -> &Id {
    match hold {
        Hold::Live(live) => &live.id,
        Hold::Ended(ended) => &ended.id,
    }
}
