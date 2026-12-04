// SPDX-License-Identifier: Apache-2.0
//! A `cancel` of a set (§4.7, §7, §8.1): the root of copies under a line is canceled by its sender
//! by naming their set, and the cancel ends every copy, whatever the set's `rest` says. The set is
//! a fact it names, so its close at its deadline is recorded first (step 4); then the cancel is one
//! entry, which states `canceled` and names the set (§1.1), and the plane ends each copy still
//! open, `canceled` at the close, right after it; the sender is told the set's one ending.

use crate::acts::Made;
use crate::admit::custody;
use crate::admit::due;
use crate::admit::entry::{refused, stating};
use crate::admit::owed::{Rooting, rooting};
use crate::admit::task::Order;
use crate::admit::task::set::{self, Recorded};
use crate::parties::acting::Attending;
use crate::parties::capacity::InCapacity;
use crate::saying::set as owing;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Bookmark, Id, Name, Time};
use crate::shape::parties::Principal;
use crate::shape::saying::{Ending, Set};

/// Names every read an act that names the set `id` needs once its id is looked up, a cancel of it,
/// an addition to an ask or an answer of one: the chain at the seat it is made as, its role and what
/// falls due on its registration, the set, what waits on it and the revision; and once the set is
/// known to hold copies, the copies of its root.
pub fn reads(made: &Made, principal: &Principal, id: &Id, round: &mut Round<'_>) {
    super::sender_reads(made, principal, round);
    let found = round.read::<kind::Set>(id.clone());
    round.read::<kind::Waiting>(id.clone());
    round.read::<kind::Revision>(());
    if let Some(Some(found)) = found
        && crate::saying::ask::asked(found).is_none()
    {
        round.read::<kind::Copies>(owing::root(found).clone());
    }
}

/// What an act that names a set finds once what fell due on its way is recorded: its author, as the
/// seat it is made as, the revision its answers are read at, what fell due, and the set as that
/// leaves it.
pub struct Named<'a> {
    /// The author, as the seat it is made as.
    pub attending: Attending<'a>,
    /// The revision its answers are read at.
    pub at: Bookmark,
    /// What fell due on its way.
    pub fallen: due::Fallen,
    /// The set, as what fell due leaves it.
    pub found: Set,
}

/// What an act that names a set is refused where its author does not attend the seat it is made
/// as (§12, **attends**), at step 3 or once its registration has ended on the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAttending {
    /// `not_holder`, whatever the set (§2; §8.1, step 3): a cancel and an addition.
    Holder,
    /// What the set is decides, before the seat (§8.1): `answer_a_copy` for a set of copies, and
    /// `not_asked` for an ask, made as a member of its expected set, as no member or as no seat,
    /// as §13's table of the sentences that read two ways has it for a member: an answer.
    Answer,
}

/// Returns the code of an act which its author does not attend the seat of, on `found`, as
/// `not_attending` says.
fn refused_as(not_attending: NotAttending, found: &Set) -> &'static str {
    match not_attending {
        NotAttending::Answer if crate::saying::ask::asked(found).is_none() => "answer_a_copy",
        NotAttending::Answer => "not_asked",
        NotAttending::Holder => "not_holder",
    }
}

/// Returns what an act that names the set `id` finds, in §8.1's order, or its refusal: the seat it
/// is made as, attended (step 3; refused as `not_attending` says, the set looked up only for its
/// code); what falls due on its registration, and the set's close at its deadline where that has
/// come (step 4), an author whose registration ended on the way refused as `not_attending` says, with
/// what fell due.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a set that does
/// not exist, for an act in a capacity it names, for a close on which anything waits and for what
/// falls due on its way that is not built.
pub fn named<'a, 'r: 'a>(
    made: &'a Made,
    principal: &'a Principal,
    id: &Id,
    not_attending: NotAttending,
    now: Time,
    round: &mut Round<'r>,
) -> Result<Result<Named<'a>, Verdict>, Stop> {
    let Rooting {
        attending,
        at,
        fallen,
    } = match rooting(made, principal, now, round)? {
        Ok(rooting) => rooting,
        Err(refusal) => {
            let Some(found) = round.need::<kind::Set>(id.clone())? else {
                return Ok(Err(refusal));
            };
            let code = refused_as(not_attending, found);
            return Ok(Err(refused(code, None)));
        }
    };
    if round.need::<kind::Set>(id.clone())?.is_none() {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act on a set that does not exist",
        )));
    }
    let returned = fallen.returned.clone();
    let (found, fallen) = set::expired(id, &returned, fallen, at, now, round)?;
    if fallen.ended(&attending.registration().id) {
        let code = refused_as(not_attending, &found);
        return Ok(Err(fallen.carried(refused(code, None))));
    }
    Ok(Ok(Named {
        attending,
        at,
        fallen,
        found,
    }))
}

/// Makes a `cancel` of the set `id` and returns its verdict (§4.7, §7, §8.1): the seat it is made
/// as, attended (`not_holder`); what falls due on its registration, and the set's close at its
/// deadline where that has come (step 4), an author whose registration ended on the way refused
/// `not_holder`; a set another principal sent, `not_owed`; one that has closed, `closed`; and else
/// its entry, stating `canceled` and naming the set, which closes it `canceled`, each copy still
/// open ended `canceled` at the close by the plane after it, its ending served to the set's tally,
/// and the set's `ending` served to its sender.
///
/// Made as no seat, it is decided by the scope's owner's rule (`owner`): `not_holder` by any but
/// the owner; by the owner, `not_owed` for a set another principal sent, and not built for one it
/// sent itself, as one of its seats.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a set that does
/// not exist, for an act made as a seat other than the one the set was sent as, for a close on
/// which anything waits, and for what falls due on its way that is not built; [`Stop::Fault`] for
/// a copy whose ending does not fit it.
pub fn cancel(
    made: &Made,
    id: &Id,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let Some(_) = made.seat else {
        return by_the_owner_of_the_set(made, principal, id, round);
    };
    let Named {
        attending,
        at,
        fallen,
        found,
    } = match named(made, principal, id, NotAttending::Holder, now, round)? {
        Ok(found) => found,
        Err(refusal) => return Ok(refusal),
    };
    let returned = fallen.returned.clone();
    let (seat, sender) = owing::sender(&found);
    if sender != principal {
        return Ok(fallen.carried(refused("not_owed", None)));
    }
    if seat != attending.seat() {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act on a set made as a seat other than the one it was sent as",
        )));
    }
    if !owing::open(&found) {
        return Ok(fallen.carried(refused("closed", None)));
    }
    let mut order = Order(fallen.after(at));
    let entry = stating(
        made,
        attending.author(&InCapacity::Alone),
        custody::named(&Name("canceled".into())),
        order.next(),
        now,
        &[id],
    );
    let copies = set::standing(&found, &returned, round)?;
    let closes = set::close(
        found,
        Ending::Canceled,
        Recorded::Act,
        &copies,
        (now, &fallen.budgets),
        &mut order,
        round,
    )?;
    Ok(fallen.carried(closes.after(entry)))
}

/// Returns the principal that sent the set `id`.
///
/// # Errors
///
/// [`Stop::Ask`] where the set is not known; [`Stop::NotBuilt`] for a set that does not exist.
fn sender<'r>(id: &Id, round: &mut Round<'r>) -> Result<Option<&'r Principal>, Stop> {
    let Some(found) = round.need::<kind::Set>(id.clone())? else {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act on a set that does not exist",
        )));
    };
    Ok(Some(owing::sender(found).1))
}

/// Returns the refusal of a cancel of the set `id` made as no seat, as the scope's owner's acts
/// as no seat are decided (`owner::unrooted`).
///
/// # Errors
///
/// As `owner::unrooted`.
fn by_the_owner_of_the_set(
    made: &Made,
    principal: &Principal,
    id: &Id,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    super::owner::unrooted(
        made,
        principal,
        id,
        sender,
        "a cancel of a set made as no seat by the scope's owner, who sent it as a seat",
        round,
    )
}
