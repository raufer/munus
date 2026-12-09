// SPDX-License-Identifier: Apache-2.0
//! What a send is made under beside the seat it is made as (§2; §3.2; §8.1, steps 4 and 5): the
//! reads the capacity it names needs, what falls due on its chain, the work it is under the binding
//! it names, and the refusal of a capacity that is no live hold of its seat.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due;
use crate::admit::entry::missed;
use crate::admit::nearest::nearest;
use crate::admit::task::covered;
use crate::parties::acting::Attending;
use crate::parties::capacity::{self, InCapacity};
use crate::seats::work;
use crate::shape::ask::{Fault, Round, Stop, Verdict, kind};
use crate::shape::ledger::Time;
use crate::shape::parties::Chain;
use crate::shape::seats::{Hold, Live, Role, Seat, Worked};

/// Names the reads that the capacity a send names needs once its chain is known: the role of the
/// binding found, for what falls due on it; or, where none is found and the send is to be refused,
/// the holds its seat does hold.
pub fn lent(made: &Made, seat: &Seat, chain: &Chain, round: &mut Round<'_>) {
    if made.capacity.is_none() {
        return;
    }
    match &chain.binding {
        Some(binding) => {
            if let Some(Some(role)) =
                round.read::<kind::Role>(crate::seats::region::of(&binding.region).1.clone())
            {
                due::reads(role, &[Hold::Live(binding.clone())], round);
            }
        }
        None => {
            round.read::<kind::Held>(seat.clone());
        }
    }
}

/// Returns what fell due on the send's chain (§8.1, step 4): on its registration of the seat it is
/// made as and on the binding it names as its capacity, in the order of the takes that began them,
/// until none is left, by `covered::brought`, as every act's step 4 brings its holds; each end
/// returns to its seat each task it was the source of custody for.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a lease broken
/// by presence with a silence; [`Stop::Fault`] for a chain whose roles are not declared.
pub fn due(
    acting: &Attending<'_>,
    lent: Option<&InCapacity<'_>>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<due::Fallen, Stop> {
    let at = *round.need::<kind::Revision>(())?;
    if round
        .need::<kind::Role>(acting.seat().role.clone())?
        .is_none()
    {
        return Err(Stop::Fault(Fault(
            "a chain at a seat whose role is not declared",
        )));
    }
    let mut lives: Vec<&Live> = vec![acting.registration()];
    if let Some(InCapacity::Held {
        named: _,
        binding,
        seat: bound,
    }) = lent
    {
        bound_role(bound, round)?;
        lives.push(*binding);
    }
    lives.sort_by_key(|live| due::taken(live));
    covered::brought(&lives, due::Fallen::default(), at, now, round)
}

/// Returns what the plane keeps of an admitted send in the capacity of a binding, whatever its
/// role's lease: work under it, which breaks the silence of a lease that work breaks (§3.2). A
/// send in no capacity keeps none.
///
/// # Errors
///
/// [`Stop::Ask`] where the binding's role is not known; [`Stop::Fault`] for a capacity at a seat
/// whose role is not declared.
pub fn worked(
    lent: &InCapacity<'_>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<Worked>, Stop> {
    match lent {
        InCapacity::Held {
            named: _,
            binding,
            seat,
        } => Ok(Some(work::kept(bound_role(seat, round)?, binding, now))),
        InCapacity::Alone => Ok(None),
    }
}

/// Returns the declaration of the role of the seat a send's capacity binds.
///
/// # Errors
///
/// [`Stop::Ask`] where it is not known; [`Stop::Fault`] for a seat whose role is not declared.
pub fn bound_role<'r>(bound: &Seat, round: &mut Round<'r>) -> Result<&'r Role, Stop> {
    round
        .need::<kind::Role>(bound.role.clone())?
        .as_ref()
        .ok_or(Stop::Fault(Fault(
            "a capacity at a seat whose role is not declared",
        )))
}

/// Returns the refusal of a send whose capacity is no live hold of the seat it is made as:
/// `capacity_ended`, with the nearest of the holds that seat does hold, those that ended on its
/// way left out (§2; §8.1).
pub fn not_held(
    made: &Made,
    seat: &Seat,
    fallen: &due::Fallen,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let Some(named) = &made.capacity else {
        return Err(Stop::Fault(Fault(
            "a capacity not held, where the send names none",
        )));
    };
    let held: Vec<Hold> = round
        .need::<kind::Held>(seat.clone())?
        .iter()
        .filter(|hold| match hold {
            Hold::Live(live) => !fallen.ended(&live.id),
            Hold::Ended(_) => true,
        })
        .cloned()
        .collect();
    let valid = capacity::valid(named, seat, &held);
    Ok(missed(
        "capacity_ended",
        nearest(&capacity::missed(named), &valid),
    ))
}
