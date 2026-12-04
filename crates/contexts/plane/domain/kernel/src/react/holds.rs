// SPDX-License-Identifier: Apache-2.0
//! Step 1 of a pass (§8.2): the ends of holds by lease or term, each returning what was in hand
//! to its seat, in the order of the takes that began them, as an act records them on its way
//! (`admit::due`). Where a hold's lease and its term end at one instant, its lease's end is
//! recorded (§5).

use alloc::vec::Vec;
use core::slice;

use crate::admit::due::{self, Fallen};
use crate::seats::region;
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, kind};
use crate::shape::ledger::{Bookmark, Time};
use crate::shape::seats::{Hold, Live, Role};

/// Names the reads that the end of the live hold `live` rests on: its role, then what its lease
/// reads, and the tasks held under it where its end has come by what is known.
pub fn reads(live: &Live, now: Time, round: &mut Round<'_>) {
    let Some(Some(role)) = round.read::<kind::Role>(region::of(&live.region).1.clone()) else {
        return;
    };
    due::reads(role, slice::from_ref(&Hold::Live(live.clone())), round);
    due::sourced(role, live, now, round);
}

/// Stops a pass that would end a hold at the end of its source (§5), which the model does not
/// record: a hold the kernel makes names no source.
///
/// # Errors
///
/// [`Stop::NotBuilt`] where a live hold among `lives` names a source.
pub fn stops(lives: &[&Live]) -> Result<(), Stop> {
    if lives.iter().any(|live| live.source.is_some()) {
        return Err(Stop::NotBuilt(NotBuilt(
            "the end of a hold at the end of its source (§5; §8.2, step 1), which the model \
             does not record",
        )));
    }
    Ok(())
}

/// Returns what fell due after `fallen` on the live holds `lives`, each by `due::fallen` in the
/// order of the takes that began them, its entries taking the places after `at` (§8.2).
///
/// # Errors
///
/// As `due::fallen`; and [`Stop::Fault`] for a hold whose role is not declared.
pub fn ended(
    mut lives: Vec<&Live>,
    mut fallen: Fallen,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Fallen, Stop> {
    lives.sort_by_key(|live| live.taken);
    for live in lives {
        let role = declared(live, round)?;
        let held = [Hold::Live(live.clone())];
        fallen = due::fallen(role, &held, fallen, at, now, round)?;
    }
    Ok(fallen)
}

/// Returns the declaration of the role of the hold `live`.
///
/// # Errors
///
/// [`Stop::Ask`] where it is not known; [`Stop::Fault`] for a role that is not declared.
fn declared<'r>(live: &Live, round: &mut Round<'r>) -> Result<&'r Role, Stop> {
    round
        .need::<kind::Role>(region::of(&live.region).1.clone())?
        .as_ref()
        .ok_or(Stop::Fault(Fault("a hold whose role is not declared")))
}
