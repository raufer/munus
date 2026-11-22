// SPDX-License-Identifier: Apache-2.0
//! An `assign` of a seat (§3.2; §3.3, rule 1; §7; §8.1): an offer to a named principal, by the
//! scope's owner acting with no seat, or by any principal as a seat it attends. Its checks come in
//! the order of §8.1's steps: the seat it is made as (`not_holder`) and the role it names
//! (`undeclared`, with the nearest names), each with nothing recorded (step 3); what fell due on
//! its author's registration, recorded first, an author whose registration ended there refused
//! `not_holder` (step 4), so that nothing else that fell due is ever carried; and the power, the
//! role's declarer's or the scope's owner's (`no_power`, step 5). Its entry names no fact, as
//! §1.1's table has it, and it moves nothing but the offer, which a take of the seat by that
//! principal reads.

use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due::{self, Fallen};
use crate::admit::entry::{admitted, by_owner_or_seat, entry, missed, refused};
use crate::admit::nearest::nearest;
use crate::seats::offer::{self, Assign};
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Time};
use crate::shape::parties::Principal;
use crate::shape::seats::Hold;

/// Names every read an `assign` of a seat needs once its id is looked up: the chain at the seat it
/// is made as, with that seat's role and what its registration's end rests on; the scope's owner;
/// the role it names, or every role's name where that is not declared; and the revision.
pub fn reads(made: &Made, assign: &Assign, principal: &Principal, round: &mut Round<'_>) {
    due::chained(made, principal, round);
    round.read::<kind::Owner>(crate::shape::rules::Scope::Space(made.space.clone()));
    if let Some(None) = round.read::<kind::Role>(assign.seat.role.clone()) {
        round.read::<kind::Roles>(());
    }
    round.read::<kind::Revision>(());
}

/// Makes the checks of an `assign` of a seat and returns its verdict.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for an assign in a
/// capacity; [`Stop::Fault`] for a chain at a seat whose role is not declared.
pub fn checks(
    made: &Made,
    assign: &Assign,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let (author, chain) = match by_owner_or_seat(made, principal, round)? {
        Ok(by) => by,
        Err(not_holder) => return Ok(not_holder),
    };
    let Some(role) = round.need::<kind::Role>(assign.seat.role.clone())? else {
        let roles = round.need::<kind::Roles>(())?;
        return Ok(missed("undeclared", nearest(&assign.seat.role, roles)));
    };
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt("an act in a capacity")));
    }
    let owner = round.need::<kind::Owner>(crate::shape::rules::Scope::Space(made.space.clone()))?;
    let at = *round.need::<kind::Revision>(())?;
    let fallen = match &chain {
        Some((seat, registration)) => {
            let Some(acting) = round.need::<kind::Role>(seat.role.clone())? else {
                return Err(Stop::Fault(Fault(
                    "a chain at a seat whose role is not declared",
                )));
            };
            let held = [Hold::Live(registration.clone())];
            due::fallen(acting, &held, Fallen::default(), at, now, round)?
        }
        None => Fallen::default(),
    };
    if let Some((_, registration)) = &chain
        && fallen.ended(&registration.id)
    {
        return Ok(fallen.carried(refused("not_holder", None)));
    }
    // Step 4 reaches the author's registration alone, and its end refuses the act: past here
    // nothing fell due on the way, and the verdict carries nothing of it.
    if owner.as_ref() != Some(principal) && role.declarer != *principal {
        return Ok(refused("no_power", None));
    }
    Ok(admitted(
        entry(made, author, at, now, &[]),
        alloc::vec![Fact::Offer(offer::of(&assign.seat, &assign.to))],
        Vec::new(),
        None,
    ))
}
