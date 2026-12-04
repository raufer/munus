// SPDX-License-Identifier: Apache-2.0
//! The scope's owner acting as no seat on a task, a message's copies or a set (§1.1, §4.5, §4.7):
//! only the owner acts so, and the act of a sender made as no seat is decided here, as the text's
//! table of the places that read two ways states and the reference model decides it.

use crate::acts::Made;
use crate::admit::due;
use crate::admit::entry::refused;
use crate::admit::task::fallen;
use crate::saying::task as read;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::Id;
use crate::shape::parties::Principal;
use crate::shape::rules::Scope;

/// Returns whether `principal` is the scope's owner of the space `made` is in, who alone acts as
/// no seat (§1.1).
///
/// # Errors
///
/// [`Stop::Ask`] where the owner is not known.
pub(super) fn owns(
    made: &Made,
    principal: &Principal,
    round: &mut Round<'_>,
) -> Result<bool, Stop> {
    let owner = round.need::<kind::Owner>(Scope::Space(made.space.clone()))?;
    Ok(owner.as_ref() == Some(principal))
}

/// Returns the refusal of an act of the party a task is owed to made as no seat: `not_holder` by
/// any but the scope's owner; by the owner, on a task another principal sent, `not_owed`, as the
/// text's table of the places that read two ways states, which no chain of its own brings anything
/// due to and which commits nothing of the task (§1.1, §4.5; §8.1, step 4).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for an act in a
/// capacity it names, on a task that does not exist, and by the owner on a task it sent itself, as
/// one of its seats, which the reference model decides as that sender's act.
pub(super) fn unowed(
    made: &Made,
    principal: &Principal,
    id: &Id,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    if let Some(refusal) = seatless(made, principal, round)? {
        return Ok(refusal);
    }
    let found = fallen::named(id, &due::Fallen::default(), round)?;
    let sender = crate::parties::principal(&read::envelope(&found).source.author);
    against(
        principal,
        sender,
        "an act on a task made as no seat by the scope's owner, who sent it as a seat",
    )
}

/// Returns the refusal of an act of the party a thing is owed to made as no seat, where its author
/// is not the scope's owner (`not_holder`), or none, for the owner (§1.1).
///
/// # Errors
///
/// [`Stop::Ask`] where the owner is not known; [`Stop::NotBuilt`] for an act in a capacity it
/// names.
pub(super) fn seatless(
    made: &Made,
    principal: &Principal,
    round: &mut Round<'_>,
) -> Result<Option<Verdict>, Stop> {
    if !owns(made, principal, round)? {
        return Ok(Some(refused("not_holder", None)));
    }
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act in a capacity it names, on a task or a turn",
        )));
    }
    Ok(None)
}

/// Returns the refusal `not_owed` of the scope's owner's act made as no seat on a thing `sender`
/// sent, where another principal sent it or none did, as the text's table of the places that read
/// two ways states, which commits nothing of it (§1.1, §4.5).
///
/// # Errors
///
/// [`Stop::NotBuilt`] in `own` where the owner sent it itself, as one of its seats, which the
/// reference model decides as that sender's act.
pub(super) fn against(
    principal: &Principal,
    sender: Option<&Principal>,
    own: &'static str,
) -> Result<Verdict, Stop> {
    if sender == Some(principal) {
        return Err(Stop::NotBuilt(NotBuilt(own)));
    }
    Ok(refused("not_owed", None))
}

/// Returns the refusal of a cancel made as no seat of the root `id` of copies, a message or a set,
/// whose sender `sender` reads: as [`seatless`], then as [`against`] in `own`.
///
/// # Errors
///
/// As [`seatless`], `sender` and [`against`].
pub(super) fn unrooted<'r>(
    made: &Made,
    principal: &Principal,
    id: &Id,
    sender: fn(&Id, &mut Round<'r>) -> Result<Option<&'r Principal>, Stop>,
    own: &'static str,
    round: &mut Round<'r>,
) -> Result<Verdict, Stop> {
    if let Some(refusal) = seatless(made, principal, round)? {
        return Ok(refusal);
    }
    against(principal, sender(id, round)?, own)
}
