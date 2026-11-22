// SPDX-License-Identifier: Apache-2.0
//! A `cancel` of a set (§4.7, §7, §8.1): the root of copies under a line is canceled by its sender
//! by naming their set, and the cancel ends every copy, whatever the set's `rest` says. The set is
//! a fact it names, so its close at its deadline is recorded first (step 4); then the cancel is one
//! entry, which states `canceled` and names the set (§1.1), and the plane ends each copy still
//! open, `canceled` at the close, right after it; the sender is told the set's one ending.

use crate::acts::Made;
use crate::admit::custody::named;
use crate::admit::due;
use crate::admit::entry::{admitted, refused, stating};
use crate::admit::task::set::{self, Recorded};
use crate::admit::task::{self, Order, fallen};
use crate::parties::capacity::InCapacity;
use crate::saying::set as owing;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Id, Name, Time};
use crate::shape::parties::Principal;
use crate::shape::saying::Ending;

/// Names every read a cancel of a set needs once its id is looked up: the chain at the seat it is
/// made as, its role and what falls due on its registration, the set, what waits on it and the
/// revision; and once the set is known, the copies of its root.
pub fn reads(made: &Made, principal: &Principal, id: &Id, round: &mut Round<'_>) {
    due::chained(made, principal, round);
    let found = round.read::<kind::Set>(id.clone());
    round.read::<kind::Waiting>(id.clone());
    round.read::<kind::Revision>(());
    if let Some(Some(found)) = found {
        round.read::<kind::Copies>(owing::root(found).clone());
    }
}

/// Makes a `cancel` of the set `id` and returns its verdict (§4.7, §7, §8.1): the seat it is made
/// as, attended (`not_holder`); what falls due on its registration, and the set's close at its
/// deadline where that has come (step 4), an author whose registration ended on the way refused
/// `not_holder`; a set another principal sent, `not_owed`; one that has closed, `closed`; and else
/// its entry, stating `canceled` and naming the set, which closes it `canceled`, each copy still
/// open ended `canceled` at the close by the plane after it, its ending served to the set's tally,
/// and the set's `ending` served to its sender.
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
    let at = *round.need::<kind::Revision>(())?;
    let attending = match task::acting(made, principal, round)? {
        Ok(attending) => attending,
        Err(refusal) => return Ok(refusal),
    };
    let fallen = fallen::chained(&attending, at, now, round)?;
    if round.need::<kind::Set>(id.clone())?.is_none() {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act on a set that does not exist",
        )));
    }
    let returned = fallen.returned.clone();
    let (found, fallen) = set::expired(id, &returned, fallen, at, now, round)?;
    if fallen.ended(&attending.registration().id) {
        return Ok(fallen.carried(refused("not_holder", None)));
    }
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
        named(&Name("canceled".into())),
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
    let mut done = admitted(entry, closes.facts, closes.served, None);
    done.follows = closes.entries;
    done.budgets = closes.budgets;
    Ok(fallen.carried(done))
}
