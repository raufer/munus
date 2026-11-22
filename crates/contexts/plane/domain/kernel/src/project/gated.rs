// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of a gated act and of the draw it holds (§5, §8.3). Until it passes, only its
//! author and those whose record would let it pass see a gated act; its author, reading as the seat
//! it acted as, sees it whole in every position, and the draw it holds while it waits and once it
//! ended without passing, when that draw is released. Once it passed, its task carries the draw, and
//! the act holds none. A witness's read, and any other reader's, stops as not built.

use crate::project::Seen;
use crate::shape::act::Gated;
use crate::shape::ask::{NotBuilt, Round, Stop, kind};
use crate::shape::ledger::{Id, Meter};
use crate::shape::parties::{Author, Principal};
use crate::shape::seats::Seat;

/// What `principal`, reading as `seat`, sees of the gated act `id`: the act whole where it is its
/// author; nothing where it does not exist.
///
/// # Errors
///
/// [`Stop::Ask`] where the act is not known; [`Stop::NotBuilt`] for a reader that is not its
/// author.
pub fn seen(
    id: &Id,
    principal: &Principal,
    seat: &Seat,
    round: &mut Round<'_>,
) -> Result<Seen, Stop> {
    let Some(found) = round.need::<kind::Gated>(id.clone())? else {
        return Ok(Seen::Nothing);
    };
    authored(found, principal, seat)?;
    Ok(Seen::Gated(found.clone()))
}

/// What `principal`, reading as `seat`, sees of the draw the gated act `id` holds on `meter`: where
/// it is its author, the budget as the act holds it while it waits and once it ended, and nothing
/// once it passed; nothing where no gated act has that id, or it holds nothing on that meter.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a reader that is
/// not its author.
pub fn budget(
    id: &Id,
    meter: &Meter,
    principal: &Principal,
    seat: &Seat,
    round: &mut Round<'_>,
) -> Result<Seen, Stop> {
    let Some(found) = round.need::<kind::Gated>(id.clone())? else {
        return Ok(Seen::Nothing);
    };
    authored(found, principal, seat)?;
    match found {
        Gated::Waiting(_) | Gated::Ended(_) => Ok(round
            .need::<kind::Budget>((id.clone(), meter.clone()))?
            .clone()
            .map_or(Seen::Nothing, Seen::Budget)),
        Gated::Passed(_) => Ok(Seen::Nothing),
    }
}

/// Holds that `principal`, reading as `seat`, is the author of `found`, as the seat it acted as.
fn authored(found: &Gated, principal: &Principal, seat: &Seat) -> Result<(), Stop> {
    let author = match found {
        Gated::Waiting(waiting) => &waiting.author,
        Gated::Passed(passed) => &passed.author,
        Gated::Ended(ended) => &ended.author,
    };
    let is = match author {
        Author::Principal {
            principal: who,
            seat: acted,
            capacity: _,
            chain: _,
        } => who == principal && acted == seat,
        Author::Owner(_) | Author::Plane(_) => false,
    };
    if is {
        Ok(())
    } else {
        Err(Stop::NotBuilt(NotBuilt(
            "a reader of a gated act that is not its author",
        )))
    }
}
