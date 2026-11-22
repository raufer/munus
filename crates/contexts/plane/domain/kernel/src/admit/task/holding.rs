// SPDX-License-Identifier: Apache-2.0
//! The registration a signal at a seat that parties hold is made under (§4.6): "at a seat that
//! parties hold, the puller's registration of the agent's seat that holds it". It is read off the
//! puller's own chain, as `Chain` reads a capacity: among the live bindings of the seat held by an
//! agent's seat, in the order `saying::turn::holders` gives, the first whose agent's seat the
//! puller attends. A turn's name belongs to that registration, and a task held there is held as
//! that agent's seat.

use crate::saying::turn;
use crate::shape::ask::{Round, Stop, kind};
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
                found = held(principal, binding, at, chain.as_ref());
            }
            Some(_) => {}
            None => known = false,
        }
    }
    found
}

/// Returns how `principal` holds `seat`, a seat that parties hold, where it does (§4.6): the first
/// of the seat's bindings, in the order of `saying::turn::holders`, at whose agent's seat the
/// principal holds the registration, its chain there naming that binding.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known.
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
        if let Some(found) = held(principal, binding, at, chain.as_ref()) {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

/// Returns the holding that `chain`, read at the agent's seat `at`, gives `principal` through
/// `binding`: where it is the principal's registration and its binding is that one.
fn held<'r>(
    principal: &Principal,
    binding: &'r Live,
    at: &'r Seat,
    chain: Option<&'r Chain>,
) -> Option<Holding<'r>> {
    let chain = chain?;
    let through = chain
        .binding
        .as_ref()
        .is_some_and(|found| found.id == binding.id);
    (through && chain.registration.holder == Holder::Principal(principal.clone())).then_some(
        Holding {
            registration: &chain.registration,
            seat: at,
        },
    )
}

/// The key of the chain at the agent's seat `at` in the capacity of `seat`.
fn key(principal: &Principal, at: &Seat, seat: &Seat) -> (Principal, Seat, Option<Capacity>) {
    (
        principal.clone(),
        at.clone(),
        Some(Capacity::Seat(seat.clone())),
    )
}
