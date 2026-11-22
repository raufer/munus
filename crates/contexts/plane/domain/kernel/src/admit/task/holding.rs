// SPDX-License-Identifier: Apache-2.0
//! The registration a signal at a seat that parties hold is made under (§4.6): "at a seat that
//! parties hold, the puller's registration of the agent's seat that holds it". It is read off the
//! puller's own chain, as `Chain` reads a capacity: among the live bindings of the seat held by an
//! agent's seat, in the order `saying::turn::holders` gives, the first whose agent's seat the
//! puller attends. A turn's name belongs to that registration, and a task held there is held as
//! that agent's seat.

use crate::saying::turn;
use crate::shape::ask::{Fault, Round, Stop, kind};
use crate::shape::parties::{Capacity, Chain, Principal};
use crate::shape::seats::{Holder, Live, Seat};

/// The registration by which a principal acts at a seat that parties hold, and the agent's seat
/// it holds the seat as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Holding<'r> {
    /// The principal's registration of the agent's seat.
    pub registration: &'r Live,
    /// The agent's seat that holds the seat.
    pub seat: &'r Seat,
}

/// Names the reads of [`holding`]: the holders of `seat`, then the chain at each agent's seat
/// among them in the capacity of `seat`; and returns what [`holding`] finds where every answer it
/// rests on is known, so that the reads that rest on it can be named in the same round.
pub fn reads<'r>(principal: &Principal, seat: &Seat, round: &mut Round<'r>) -> Option<Holding<'r>> {
    let holders = round.read::<kind::Holders>(seat.clone())?;
    let mut found = None;
    let mut known = true;
    for binding in turn::holders(holders, seat) {
        let Holder::Seat(at) = &binding.holder else {
            continue;
        };
        match round.read::<kind::Chain>(key(principal, at, seat)) {
            Some(chain) if known && found.is_none() => {
                found = held(principal, at, chain.as_ref()).ok().flatten();
            }
            Some(_) => {}
            None => known = false,
        }
    }
    found
}

/// Returns how `principal` holds `seat`, a seat that parties hold, where it does (§4.6): through
/// the first of the seat's bindings, in the order of `saying::turn::holders`, whose agent's seat
/// the principal attends, by its registration of that seat. The chain there names that binding,
/// since it reads a capacity in the same order.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a chain whose
/// registration is another principal's.
pub fn holding<'r>(
    principal: &Principal,
    seat: &Seat,
    round: &mut Round<'r>,
) -> Result<Option<Holding<'r>>, Stop> {
    let holders = round.need::<kind::Holders>(seat.clone())?;
    for binding in turn::holders(holders, seat) {
        let Holder::Seat(at) = &binding.holder else {
            continue;
        };
        let chain = round.need::<kind::Chain>(key(principal, at, seat))?;
        if let Some(found) = held(principal, at, chain.as_ref())? {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

/// Returns the holding that `chain`, read at the agent's seat `at`, gives `principal`: its
/// registration of that seat, where it attends it.
///
/// # Errors
///
/// [`Stop::Fault`] for a chain whose registration is another principal's.
fn held<'r>(
    principal: &Principal,
    at: &'r Seat,
    chain: Option<&'r Chain>,
) -> Result<Option<Holding<'r>>, Stop> {
    let Some(chain) = chain else {
        return Ok(None);
    };
    if chain.registration.holder != Holder::Principal(principal.clone()) {
        return Err(Stop::Fault(Fault(
            "a chain whose registration is another principal's",
        )));
    }
    Ok(Some(Holding {
        registration: &chain.registration,
        seat: at,
    }))
}

/// The key of the chain at the agent's seat `at` in the capacity of `seat`.
fn key(principal: &Principal, at: &Seat, seat: &Seat) -> (Principal, Seat, Option<Capacity>) {
    (
        principal.clone(),
        at.clone(),
        Some(Capacity::Seat(seat.clone())),
    )
}
