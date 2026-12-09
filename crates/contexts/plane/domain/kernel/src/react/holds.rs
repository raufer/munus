// SPDX-License-Identifier: Apache-2.0
//! Step 1 of a pass (§8.2): the ends of holds by lease or term, each returning what was in hand
//! to its seat, in the order of the takes that began them, until none is left, by the one path an
//! act records them by on its way (`admit::task::covered::brought`). Where a hold's lease and its
//! term end at one instant, its lease's end is recorded (§5).

use alloc::vec::Vec;
use core::slice;

use crate::admit::due::{self, Fallen};
use crate::admit::task::covered;
use crate::seats::region;
use crate::shape::ask::{NotBuilt, Round, Stop, kind};
use crate::shape::ledger::{Bookmark, Time};
use crate::shape::seats::{Hold, Live};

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

/// Returns what fell due after `fallen` on the live holds `lives`, brought up to date in the order
/// of the takes that began them ([`due::taken`]) and again while a pass records an end, until none
/// is left, by `covered::brought`, as an act's step 4 brings its own (§8.1, step 4; §8.2, step 1):
/// a registration's end leaves its seat unattended, and a hold that seat holds whose lease
/// presence breaks lapses at the same pass, before the deadline of a task held under it. Its
/// entries take the places after `at` (§1.1).
///
/// # Errors
///
/// As `covered::brought`; and [`Stop::Fault`] for a hold whose role is not declared, and for one
/// whose role has neither a lease nor a term, which falls due at no time.
pub fn ended(
    mut lives: Vec<&Live>,
    fallen: Fallen,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Fallen, Stop> {
    lives.sort_by_key(|live| due::taken(live));
    for live in &lives {
        let role = due::declared(live, "a hold whose role is not declared", round)?;
        if crate::seats::read::due(role, live).is_none() {
            return Err(super::no_time());
        }
    }
    covered::brought(&lives, fallen, at, now, round)
}
