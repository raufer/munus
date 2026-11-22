// SPDX-License-Identifier: Apache-2.0
//! What an ending or a cost moves of the budgets above a task (§1.5): the chain of budgets a change
//! at one carrier reaches, each task whose budget records an overrun, and the plane's entry for
//! each overrun.

use alloc::vec;
use alloc::vec::Vec;

use crate::admit::entry::reaction;
use crate::admit::task::Order;
use crate::ledger::budget;
use crate::shape::ask::{Fault, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Carried, Entry, Fact, Id, Meter, Time};
use crate::shape::machine::Reaction;

/// What moves at the first budget of a chain (§1.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// A cost counts at it: what moves reaches above it only once its carrier has ended.
    Cost,
    /// Its carrier ends in this step: what moves reaches the budget it was drawn on.
    Ending,
}

/// Returns the chain of budgets on `meter` that a change at the one `carrier` carries reaches:
/// that one, then each above it while its carrier has ended, the first's carrier counted as ended
/// where it ends in this step (§1.5). Each is read as `moved` leaves it, where something earlier in
/// the same step moved it, and else as the store answers it.
///
/// # Errors
///
/// [`Stop::Ask`] where a budget of the chain is not known; [`Stop::Fault`] where `carrier`
/// carries none on `meter`.
pub fn chain(
    carrier: &Id,
    meter: &Meter,
    reach: Reach,
    moved: &[Carried],
    round: &mut Round<'_>,
) -> Result<Vec<Carried>, Stop> {
    let kept = |carrier: Id, round: &mut Round<'_>| -> Result<Option<Carried>, Stop> {
        if let Some(found) = moved
            .iter()
            .rev()
            .find(|carried| carried.carrier == carrier && carried.budget.meter == *meter)
        {
            return Ok(Some(found.clone()));
        }
        Ok(round
            .need::<kind::Budget>((carrier, meter.clone()))?
            .clone())
    };
    let Some(first) = kept(carrier.clone(), round)? else {
        return Err(Stop::Fault(Fault(
            "a budget that its carrier does not keep",
        )));
    };
    let mut above = match reach {
        Reach::Cost => budget::reaches(&first).cloned(),
        Reach::Ending => first.budget.drawn_on.clone(),
    };
    let mut chain = vec![first];
    while let Some(next) = above {
        let Some(next) = kept(next, round)? else {
            return Err(Stop::Fault(Fault("a budget drawn on one that is not kept")));
        };
        above = budget::reaches(&next).cloned();
        chain.push(next);
    }
    Ok(chain)
}

/// Returns each task whose budget among `overruns` records an overrun, as it stands, once each:
/// the overrun's entry names it, so the verdict carries it (§1.1).
///
/// # Errors
///
/// [`Stop::Ask`] where a task is not known; [`Stop::Fault`] for a budget whose task the store does
/// not keep.
pub fn carriers(overruns: &[Carried], round: &mut Round<'_>) -> Result<Vec<Fact>, Stop> {
    let mut facts = Vec::new();
    let mut seen: Vec<&Id> = Vec::new();
    for carried in overruns {
        if seen.contains(&&carried.carrier) {
            continue;
        }
        seen.push(&carried.carrier);
        let Some(found) = round.need::<kind::Task>(carried.carrier.clone())? else {
            return Err(Stop::Fault(Fault("a budget whose task is not kept")));
        };
        facts.push(Fact::Task(found.clone()));
    }
    Ok(facts)
}

/// Returns the plane's entry for each overrun recorded at `overruns`, in order, each taking the
/// next place after `order`'s (§1.5, §8.2): it states the meter, and names the budget's task.
#[must_use]
pub fn overruns(overruns: &[Carried], now: Time, order: &mut Order) -> Vec<Entry> {
    overruns
        .iter()
        .map(|carried| {
            reaction(
                Reaction::Overrun,
                Declared {
                    said: vec![Said::Name(carried.budget.meter.0.clone())],
                    ..Declared::default()
                },
                order.next(),
                now,
                &[&carried.carrier],
            )
        })
        .collect()
}
