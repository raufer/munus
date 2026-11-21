// SPDX-License-Identifier: Apache-2.0
//! A cost's record (§1.5, §8.1): a `witness` of what was spent on a task, made as a seat its
//! author attends. Its checks come in the order that §8.1's table gives a cost: `undeclared_meter`,
//! `no_such_fact`, `no_power`, `negative_cost`. What it moves is `ledger::budget::cost`, on the
//! chain from the nearest budget at or above its task, and the plane's `overrun` follows for each
//! budget it passes.

use alloc::vec;

use crate::acts::Made;
use crate::admit::entry::{admitted, refused, stating};
use crate::admit::task::{self, Order};
use crate::ledger::{budget, meter};
use crate::saying::cost::{self as said, Cost};
use crate::saying::on;
use crate::saying::stamp;
use crate::saying::task as read;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Time};
use crate::shape::parties::{Party, Principal};

/// Names every read a cost needs once its id is looked up: the chain at the seat it is made as
/// and its role, the meter where it is not built in, the task and the revision.
pub fn reads(made: &Made, cost: &Cost, principal: &Principal, round: &mut Round<'_>) {
    task::seat_reads(made, principal, round);
    if !meter::built_in(&cost.meter) {
        round.read::<kind::Meter>(cost.meter.clone());
    }
    round.read::<kind::Task>(cost.task.clone());
    round.read::<kind::Revision>(());
}

/// Makes the cost's checks and returns its verdict (§1.5): the seat it is made as, attended
/// (`not_holder`); a meter neither built in nor declared; a task that does not exist; a party that
/// neither held custody of the task, as the seat it acts as, nor is named by the meter; and an
/// amount below 0. It counts against the nearest budget at or above its task, and reaches each
/// above it through tasks that have ended.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a cost in a
/// capacity, and one on a task whose end falls due.
pub fn checks(
    made: &Made,
    cost: &Cost,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let attending = match task::acting(made, principal, round)? {
        Ok(attending) => attending,
        Err(refusal) => return Ok(refusal),
    };
    let seat = attending.seat();
    let recorders = if meter::built_in(&cost.meter) {
        None
    } else {
        round.need::<kind::Meter>(cost.meter.clone())?.as_deref()
    };
    if let Err(why) = meter::named(&cost.meter, recorders) {
        return Ok(refused(why.code(), None));
    }
    let Some(found) = round.need::<kind::Task>(cost.task.clone())? else {
        return Ok(refused("no_such_fact", None));
    };
    let by = match meter::recorder(
        &Party::Seat(seat.clone()),
        &on::held_as(found, principal),
        recorders.unwrap_or_default(),
    ) {
        Ok(by) => by,
        Err(why) => return Ok(refused(why.code(), None)),
    };
    if let Err(why) = meter::spent(cost.amount) {
        return Ok(refused(why.code(), None));
    }
    if read::due(found, now) {
        return Err(Stop::NotBuilt(NotBuilt(
            "what falls due on the task: the end at its deadline",
        )));
    }
    let moved = match stamp::nearest(found, &cost.meter) {
        Some(carrier) => budget::cost(
            task::chain(&carrier, &cost.meter, task::Reach::Cost, round)?,
            cost.amount,
        ),
        None => budget::Moved::default(),
    };
    let mut order = Order(*round.need::<kind::Revision>(())?);
    let entry = stating(
        made,
        attending.author(&crate::parties::capacity::InCapacity::Alone),
        said::declared(cost, by),
        order.next(),
        now,
        &[&cost.task],
    );
    let mut verdict = admitted(entry, vec![Fact::Task(found.clone())], vec![], None);
    verdict.follows = task::overruns(&moved.overruns, now, &mut order);
    let above: alloc::vec::Vec<_> = moved
        .overruns
        .iter()
        .filter(|carried| carried.carrier != cost.task)
        .cloned()
        .collect();
    verdict.facts.extend(task::carriers(&above, round)?);
    verdict.budgets = moved.budgets;
    Ok(verdict)
}
