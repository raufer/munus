// SPDX-License-Identifier: Apache-2.0
//! An `attend` (§4.6, §7): a runtime's end of a turn, naming it. Only the registration that
//! pulled the turn, at its incarnation, attends it, and once (`no_such_turn`); past its hour it
//! has ended unfinished (`turn_ended`). It completes, with the detail `attention`, each task the
//! turn fetched that the cursor shows was shown and that the seat has not taken on, and the plane's
//! `end` follows for each. It names those tasks, so what is due on them is recorded first (§8.1,
//! step 4): one past its deadline has ended `expired`, whether or not the courier passed, and the
//! attend does not complete it.

use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::entry::{admitted, refused, stating};
use crate::admit::task::{self, Order};
use crate::saying::on;
use crate::saying::task as read;
use crate::saying::turn;
use crate::shape::ask::{Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Id, Name, Time};
use crate::shape::parties::Principal;
use crate::shape::seats::Seat;
use crate::shape::task::{By, Ending, Task};
use crate::shape::turn::{Item, Served, Turn};

/// Names every read an `attend` needs once its id is looked up: the chain at the seat it is made
/// as and its role, with what falls due on its registration, and the revision; then the turn its
/// registration pulled under the name, at its incarnation; then each task the turn fetched, with
/// what a copy under a line needs of its set, the registration's cursors at the seat, and what the
/// seat's head was served.
pub fn reads(made: &Made, named: &Name, principal: &Principal, round: &mut Round<'_>) {
    let Some(seat) = &made.seat else {
        return;
    };
    task::seat_reads(made, principal, round);
    crate::admit::due::chained(made, principal, round);
    round.read::<kind::Revision>(());
    let Some(Some(chain)) = round.read::<kind::Chain>((principal.clone(), seat.clone(), None))
    else {
        return;
    };
    let registration = &chain.registration;
    let key = (
        registration.id.clone(),
        registration.generation,
        named.clone(),
    );
    let Some(Some(found)) = round.read::<kind::Turn>(key) else {
        return;
    };
    for fetched in turn::fetched(found) {
        if let Some(Some(task)) = round.read::<kind::Task>(fetched.task.clone()) {
            task::set::reads(task, round);
        }
    }
    round.read::<kind::Cursor>((registration.id.clone(), seat.clone()));
    round.read::<kind::Head>(seat.clone());
}

/// Makes the attend's checks and returns its verdict: the seat it is made as, attended
/// (`not_holder`), as §2 has it, with no search for the seat whose turn it is; what falls due on
/// the registration by which its author attends it, recorded first, an author whose registration
/// ended on the way refused `not_holder` with that end (§8.1, step 4); a turn its
/// registration did not pull at this incarnation, or one already attended (`no_such_turn`); one
/// past its hour (`turn_ended`); then what is due on each task it would complete, which it names,
/// recorded first, one past its deadline ending `expired` (step 4). Its entry ends the turn at its
/// revision, and each task it completes by attention follows, in the order of the tasks' ids.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for what it meets
/// that is not built.
pub fn checks(
    made: &Made,
    named: &Name,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let acting = task::acting(made, principal, round)?;
    let (attending, seat) = match acting {
        Ok(attending) => (attending, attending.seat()),
        Err(refusal) => return Ok(refusal),
    };
    let registration = attending.registration();
    let at = *round.need::<kind::Revision>(())?;
    let lapsed = task::fallen::chained(&attending, at, now, round)?;
    if !lapsed.due.is_empty() {
        return Ok(lapsed.carried(refused("not_holder", None)));
    }
    let key = (
        registration.id.clone(),
        registration.generation,
        named.clone(),
    );
    let Some(found) = round.need::<kind::Turn>(key)? else {
        return Ok(refused("no_such_turn", None));
    };
    match found {
        Turn::Ended(_) => return Ok(refused("no_such_turn", None)),
        Turn::Open(_) if !turn::open(found, now) => return Ok(refused("turn_ended", None)),
        Turn::Open(_) => {}
    }
    let mut tasks: Vec<Id> = turn::fetched(found)
        .iter()
        .map(|fetched| fetched.task.clone())
        .collect();
    tasks.sort();
    tasks.dedup();
    let shown = shown_through(registration, seat, round)?;
    let mut fallen = lapsed;
    let mut completing = Vec::new();
    for id in tasks {
        let Some(stored) = round.need::<kind::Task>(id.clone())? else {
            continue;
        };
        if !completes(stored, principal, seat, shown, round)? {
            continue;
        }
        let (standing, after) = task::fallen::expire(stored.clone(), fallen, at, now, round)?;
        fallen = after;
        completing.push((id, standing));
    }
    let mut order = Order(fallen.after(at));
    let entry = stating(
        made,
        attending.author(&crate::parties::capacity::InCapacity::Alone),
        made.stated.declared(),
        order.next(),
        now,
        &[],
    );
    let ended = turn::attended(found.clone(), entry.revision, now).map_err(Stop::Fault)?;
    let mut verdict = admitted(entry, Vec::new(), Vec::new(), None);
    verdict.turns.push(ended);
    for (id, standing) in completing {
        if !completes(&standing, principal, seat, shown, round)? {
            continue;
        }
        let ending = Ending::Completed(By::Attention);
        verdict
            .follows
            .push(task::ended(&id, ending, now, &mut order));
        let ends = task::ends(&standing, ending, now, &mut order, round)?;
        verdict.follows.extend(ends.follows);
        verdict.facts.extend(ends.facts);
        verdict.facts.push(Fact::Task(ends.task));
        verdict.heads.extend(ends.served);
        verdict.budgets.extend(ends.budgets);
    }
    Ok(fallen.carried(verdict))
}

/// Returns how far the seat was shown through, by the registration's cursor at it: a position on
/// its head (§4.6); none where it reported none.
fn shown_through(
    registration: &crate::shape::seats::Live,
    seat: &Seat,
    round: &mut Round<'_>,
) -> Result<Option<u64>, Stop> {
    let (_, shown) = round.need::<kind::Cursor>((registration.id.clone(), seat.clone()))?;
    Ok(shown.map(|cursor| cursor.position.0))
}

/// Returns whether an attend by `principal` as `seat` completes `found` (§4.4, §4.6): it is open
/// with that principal, as that seat, as its custodian; the seat has not taken it on, under this
/// custody or an earlier one; and the seat's cursor has passed the `task` its head was served.
fn completes(
    found: &Task,
    principal: &Principal,
    seat: &Seat,
    shown: Option<u64>,
    round: &mut Round<'_>,
) -> Result<bool, Stop> {
    let custodian =
        read::custody(found).is_some_and(|custody| on::is(&custody.custodian, principal, seat));
    let untaken = match found {
        Task::Taken(taken) => taken.taken_on.is_none(),
        Task::Gated(_) | Task::Waiting(_) | Task::Working(_) | Task::Closed(_) => false,
    };
    if !custodian || !untaken {
        return Ok(false);
    }
    let Some(shown) = shown else {
        return Ok(false);
    };
    let head = round.need::<kind::Head>(read::to(found).clone())?;
    let served = head
        .iter()
        .position(|served: &Served| served.word == Item::Task && served.fact == *read::id(found));
    Ok(served.is_some_and(|at| u64::try_from(at).is_ok_and(|at| at < shown)))
}
