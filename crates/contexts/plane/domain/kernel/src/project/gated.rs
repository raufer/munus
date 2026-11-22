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
use crate::time::gated;

/// Who reads a gated act: the principal, and the seat it reads as.
pub type Reading<'a> = (&'a Principal, &'a Seat);

/// What `reading` sees of the gated act `id`: the act whole where it is its author; nothing where it
/// does not exist.
///
/// # Errors
///
/// [`Stop::Ask`] where the act is not known; [`Stop::NotBuilt`] for a reader that is not its
/// author.
pub fn seen(id: &Id, reading: Reading<'_>, round: &mut Round<'_>) -> Result<Seen, Stop> {
    Ok(authored(id, reading, round)?.map_or(Seen::Nothing, |found| Seen::Gated(found.clone())))
}

/// What `reading` sees of the draw the gated act `id` holds on `meter`: where it is its author, the
/// budget as the act holds it while it waits and once it ended, and nothing once it passed; nothing
/// where no gated act has that id, or it holds nothing on that meter.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a reader that is
/// not its author.
pub fn budget(
    id: &Id,
    meter: &Meter,
    reading: Reading<'_>,
    round: &mut Round<'_>,
) -> Result<Seen, Stop> {
    match authored(id, reading, round)? {
        Some(Gated::Waiting(_) | Gated::Ended(_)) => Ok(round
            .need::<kind::Budget>((id.clone(), meter.clone()))?
            .clone()
            .map_or(Seen::Nothing, Seen::Budget)),
        Some(Gated::Passed(_)) | None => Ok(Seen::Nothing),
    }
}

/// Returns the gated act `id` where `reading` is its author, as the seat it acted as; none where no
/// gated act has that id.
///
/// # Errors
///
/// [`Stop::Ask`] where the act is not known; [`Stop::NotBuilt`] for a reader that is not its
/// author.
fn authored<'r>(
    id: &Id,
    (principal, seat): Reading<'_>,
    round: &mut Round<'r>,
) -> Result<Option<&'r Gated>, Stop> {
    let Some(found) = round.need::<kind::Gated>(id.clone())? else {
        return Ok(None);
    };
    let is = match gated::author(found) {
        Author::Principal {
            principal: who,
            seat: acted,
            capacity: _,
            chain: _,
        } => who == principal && acted == seat,
        Author::Owner(_) | Author::Plane(_) => false,
    };
    if is {
        Ok(Some(found))
    } else {
        Err(Stop::NotBuilt(NotBuilt(
            "a reader of a gated act that is not its author",
        )))
    }
}
