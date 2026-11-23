// SPDX-License-Identifier: Apache-2.0
//! What a send is made under (§1.5, §10): its parent, by its turn and §10's table, the hold of its
//! parent where it states a budget, and the budget it draws from the nearest one at or above its
//! parent, on each meter it names.

use alloc::vec::Vec;

use crate::admit::entry::{refusal, refused};
use crate::ledger::{budget, meter};
use crate::parties::acting::Attending;
use crate::saying::on;
use crate::saying::parent::{self, Said, Under};
use crate::saying::send::{self, Send};
use crate::saying::stamp;
use crate::shape::ask::{Fault, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Amount, Budget, Carried, Id, Time};
use crate::shape::machine::Values;
use crate::shape::task::Task;

/// Returns the task a send is made under, where it has a parent, or its refusal (§10): §10's table
/// in its order, from what it said of its turn, the parent it named, and the turn its registration
/// pulled under that name at its incarnation; then, where it states a budget, a parent its author
/// holds in custody, as the seat it acts as (`not_custodian`).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a parent its turn
/// fetched that the store does not hold.
pub fn parent<'a>(
    send: &Send,
    acting: &Attending<'_>,
    now: Time,
    round: &mut Round<'a>,
) -> Result<Result<Option<&'a Task>, Verdict>, Stop> {
    let found = match turned(send.turn.as_ref(), send.parent.as_ref(), acting, now, round)? {
        Ok(Some(found)) => found,
        Ok(None) => return Ok(Ok(None)),
        Err(refusal) => return Ok(Err(refusal)),
    };
    if !send.budget.is_empty() {
        let held = crate::saying::task::custody(found)
            .is_some_and(|custody| on::is(&custody.custodian, acting.principal(), acting.seat()));
        if !held {
            return Ok(Err(refused("not_custodian", None)));
        }
    }
    Ok(Ok(Some(found)))
}

/// Returns the task an act that opens something is made under, from what it said of its turn,
/// `turn`, and the parent it named, `named`, where it has a parent, or its refusal: §10's table in
/// its order, and the turn its author's registration pulled under that name at its incarnation.
///
/// # Errors
///
/// As [`parent`].
pub fn turned<'a>(
    turn: Option<&Said>,
    named: Option<&Id>,
    acting: &Attending<'_>,
    now: Time,
    round: &mut Round<'a>,
) -> Result<Result<Option<&'a Task>, Verdict>, Stop> {
    let registration = acting.registration();
    let open = round.need::<kind::OpenTurn>((registration.id.clone(), acting.seat().clone()))?;
    let pulled = match parent::under(turn, named, open.as_ref()) {
        Ok(Under::Nothing) => return Ok(Ok(None)),
        Ok(Under::Turn(pulled)) => pulled,
        Err(why) => return Ok(Err(refused(why.code(), None))),
    };
    let key = (registration.id.clone(), registration.generation, pulled);
    let fetched = round.need::<kind::Turn>(key)?;
    let id = match parent::parent(fetched.as_ref(), named, now) {
        Ok(Some(id)) => id,
        Ok(None) => return Ok(Ok(None)),
        Err(why) => return Ok(Err(refused(why.code(), None))),
    };
    match round.need::<kind::Task>(id)? {
        Some(found) => Ok(Ok(Some(found))),
        None => Err(Stop::Fault(Fault(
            "a parent its turn fetched that is not held",
        ))),
    }
}

/// What a send draws on each meter it names: the budget each of its tasks is given, stamped with
/// the task it was drawn on, and each budget above at its new numbers.
pub type Drawn = (Vec<Budget>, Vec<Carried>);

/// Returns what a send under `parent` draws, meter by meter in the order it names them, or its
/// refusal (§1.5): a meter neither built in nor declared (`undeclared_meter`); where the nearest
/// budget at or above its parent was overrun (`overrun`); where the sum it gives, its amount for
/// each of its tasks, each copy at its seat or each address of its selection, is more than is left
/// there (`over_budget`, with what is left). Each task is given the amount. Where nothing above carries a budget on a meter, nothing bounds it there, and it draws
/// on nothing.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a budget its parent's
/// stamp names that the store does not keep.
pub fn drawn(
    send: &Send,
    parent: Option<&Task>,
    round: &mut Round<'_>,
) -> Result<Result<Drawn, Verdict>, Stop> {
    let mut given = Vec::new();
    let mut moved: Vec<Carried> = Vec::new();
    for (named, amount) in &send.budget {
        if !meter::built_in(named) {
            let declared = round.need::<kind::Meter>(named.clone())?;
            if let Err(why) = meter::named(named, declared.as_deref()) {
                return Ok(Err(refused(why.code(), None)));
            }
        }
        let source = parent.and_then(|parent| stamp::nearest(parent, named));
        let above = match &source {
            Some(carrier) => {
                let kept = moved
                    .iter()
                    .find(|carried| carried.carrier == *carrier && carried.budget.meter == *named)
                    .cloned();
                match kept {
                    Some(kept) => Some(kept),
                    None => Some(
                        round
                            .need::<kind::Budget>((carrier.clone(), named.clone()))?
                            .clone()
                            .ok_or(Stop::Fault(Fault(
                                "a budget a parent's stamp names that is not kept",
                            )))?,
                    ),
                }
            }
            None => None,
        };
        let sum = Amount(amount.0.saturating_mul(i64::from(send::tasks(send))));
        match budget::draw(above.as_ref(), sum) {
            Ok(Some(drawn)) => {
                moved.retain(|carried| {
                    !(carried.carrier == drawn.carrier
                        && carried.budget.meter == drawn.budget.meter)
                });
                moved.push(drawn);
            }
            Ok(None) => {}
            Err(why @ budget::Refused::Overrun) => return Ok(Err(refused(why.code(), None))),
            Err(why @ budget::Refused::OverBudget { left }) => {
                return Ok(Err(refusal(why.code(), None, Values::Left(left))));
            }
        }
        given.push(Budget {
            meter: named.clone(),
            amount: *amount,
            drawn_on: source,
        });
    }
    Ok(Ok((given, moved)))
}
