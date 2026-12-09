// SPDX-License-Identifier: Apache-2.0
//! The scope's owner acting as no seat on a task, a message's copies or a set (§1.1, §4.5, §4.7):
//! only the owner acts so, and the act of a sender made as no seat is decided here, as the text's
//! table of the places that read two ways states and the reference model decides it. A cancel made
//! as no seat comes here from `Admit` whatever it names ([`cancel`]); an amend, from `owed`. The
//! reads of the author of a sender's act are named here too, as no seat or as a seat.

use crate::acts::{Canceling, Made};
use crate::admit::due;
use crate::admit::entry::refused;
use crate::admit::task::fallen;
use crate::saying::task as read;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::Id;
use crate::shape::parties::Principal;
use crate::shape::rules::Scope;

/// Names the reads of the author of an act of a sender: the scope's owner, where it is made as no
/// seat; else the chain at the seat it is made as, its role and what falls due on its registration.
/// The owner is named first, in the round that names what the act names: left out, the check that
/// needs it would ask it after them in that same round, so it costs no round, and each act's test
/// of its rounds holds where it is named.
pub fn sender_reads(made: &Made, principal: &Principal, round: &mut Round<'_>) {
    if made.seat.is_none() {
        round.read::<kind::Owner>(Scope::Space(made.space.clone()));
    }
    due::chained(made, principal, round);
}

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

/// Returns the refusal of a cancel made as no seat, of a task, of a message, the root of its
/// copies, or of a set (§1.1, §4.5, §4.7): `not_holder` by any but the scope's owner; by the owner,
/// `not_owed` on what another principal sent, and on a message that opened no task, an ask's or
/// one about a task (§4.3), as the text's table of the places that read two ways states and the
/// reference model decides it. Whose it is decides before what it names is read, so a party that
/// is not the owner learns nothing of which ids exist (§8.1, "Whose before what"). It records
/// nothing: no chain of the owner's acting as no seat brings anything due (§8.1, step 4).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for an act in a
/// capacity it names; by the owner, for a task, a message or a set that does not exist, and for
/// the message of copies under a line, whose root is their set (§4.7), as the cancel made as a
/// seat stops on them (`root::sender`, `set::sender`), where the reference model admits the
/// owner's own and refuses another's `not_owed`; and by the owner, on what it sent itself as one of
/// its seats, which the reference model decides as that sender's act.
pub fn cancel(
    made: &Made,
    canceling: &Canceling,
    principal: &Principal,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    if let Some(refusal) = seatless(made, principal, round)? {
        return Ok(refusal);
    }
    match canceling {
        Canceling::Task(id) => tasked(principal, id, round),
        Canceling::Message(id) => against(
            principal,
            super::root::sender(id, round)?,
            "a cancel of a message made as no seat by the scope's owner, who sent it as a seat",
        ),
        Canceling::Set(id) => against(
            principal,
            super::set::sender(id, round)?,
            "a cancel of a set made as no seat by the scope's owner, who sent it as a seat",
        ),
    }
}

/// Returns the refusal of an act of the party a task is owed to made as no seat, an amend: as
/// [`cancel`] decides one on a task, which no chain of its own brings anything due to and which
/// commits nothing of the task (§1.1, §4.5; §8.1, step 4).
///
/// # Errors
///
/// As [`cancel`], on a task.
pub(super) fn unowed(
    made: &Made,
    principal: &Principal,
    id: &Id,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    if let Some(refusal) = seatless(made, principal, round)? {
        return Ok(refusal);
    }
    tasked(principal, id, round)
}

/// Returns the refusal of the scope's owner's act made as no seat on the task `id`, as [`against`]
/// decides it by the task's sender.
///
/// # Errors
///
/// [`Stop::Ask`] where the task is not known; [`Stop::NotBuilt`] for a task that does not exist,
/// and as [`against`].
fn tasked(principal: &Principal, id: &Id, round: &mut Round<'_>) -> Result<Verdict, Stop> {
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
fn seatless(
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
fn against(
    principal: &Principal,
    sender: Option<&Principal>,
    own: &'static str,
) -> Result<Verdict, Stop> {
    if sender == Some(principal) {
        return Err(Stop::NotBuilt(NotBuilt(own)));
    }
    Ok(refused("not_owed", None))
}
