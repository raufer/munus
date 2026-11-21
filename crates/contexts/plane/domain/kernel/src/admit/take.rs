// SPDX-License-Identifier: Apache-2.0
//! A `take` of a seat in its taker's own name (§3.1, §3.3, §8.1): its checks in the order that
//! §8.1's table gives a take, `undeclared`, `superseded`, `not_holder`, `revoked`,
//! `not_eligible`, `full`.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::entry::{admitted, entry, refused};
use crate::ledger::order::next;
use crate::seats::take::{self, May, Take};
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Name, Time};
use crate::shape::machine::Receipt;
use crate::shape::parties::{Author, Principal};
use crate::shape::rules::Scope;
use crate::shape::seats::{Hold, Holder};

/// The word of a hold, the kind of fact whose id the plane makes for a take.
const HOLD: &str = "hold";

/// Names every read the take needs once its id is looked up: the role, the holds that cover the
/// seat, whether its principal is revoked, the holds begun at the seat, the revision and the
/// hold's id; and, for an agent's default eligibility, whether the seat is offered to it.
pub fn reads(made: &Made, take: &Take, principal: &Principal, round: &mut Round<'_>) {
    let role = round.read::<kind::Role>(take.seat.role.clone());
    round.read::<kind::Holders>(take.seat.clone());
    round.read::<kind::Revoked>((principal.clone(), Scope::Space(made.space.clone())));
    round.read::<kind::Begun>(take.seat.clone());
    round.read::<kind::Revision>(());
    round.read::<kind::Made>((Name(HOLD.into()), 1));
    if let Some(Some(role)) = role
        && take::may(role, principal) == May::IfOffered
    {
        round.read::<kind::Offered>((take.seat.clone(), principal.clone()));
    }
}

/// Makes the take's checks and returns its verdict: a role not declared, a principal revoked
/// (§10), a seat that is not an agent's or a principal not eligible (§3.1, §3.2), what falls due
/// on the holds that cover the seat (§8.1, step 4), and a place free (§3.3, rule 2).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a take made
/// as a seat or in a capacity, of a role not declared, of a seat its principal already attends,
/// where an end may fall due, or where no place is free.
pub fn checks(
    made: &Made,
    take: &Take,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let not_built = |what: &'static str| Err(Stop::NotBuilt(NotBuilt(what)));
    if made.seat.is_some() {
        return not_built("a take made as a seat: a binding");
    }
    if made.capacity.is_some() {
        return not_built("an act in a capacity");
    }
    let Some(role) = round.need::<kind::Role>(take.seat.role.clone())? else {
        return not_built("the nearest valid names of a role not declared");
    };
    let scope = Scope::Space(made.space.clone());
    if *round.need::<kind::Revoked>((principal.clone(), scope))? {
        return Ok(refused("revoked", None));
    }
    if !role.keys {
        return Ok(refused("not_eligible", None));
    }
    let eligible = match take::may(role, principal) {
        May::Take => true,
        May::IfOffered => *round.need::<kind::Offered>((take.seat.clone(), principal.clone()))?,
        May::Not => false,
    };
    if !eligible {
        return Ok(refused("not_eligible", None));
    }
    let holders = round.need::<kind::Holders>(take.seat.clone())?;
    if !holders.is_empty() && (role.lease.is_some() || role.term.is_some()) {
        return not_built("what falls due on a hold that covers the place");
    }
    if holders.iter().any(|hold| attends(hold, principal)) {
        return not_built("a take of a seat its principal already attends");
    }
    if !take::free(role, holders, 1) {
        return not_built("a full seat's holders, in a refusal");
    }
    let begun = *round.need::<kind::Begun>(take.seat.clone())?;
    let at = *round.need::<kind::Revision>(())?;
    let id = round.need::<kind::Made>((Name(HOLD.into()), 1))?.clone();
    let hold = take::begun(
        id.clone(),
        principal.clone(),
        take.seat.clone(),
        role,
        begun,
        next(at),
        now,
    );
    let author = Author::Principal {
        principal: principal.clone(),
        seat: take.seat.clone(),
        capacity: None,
        chain: Vec::new(),
    };
    Ok(admitted(
        entry(made, author, at, now, &[&id]),
        vec![Fact::Hold(hold)],
        Vec::new(),
        Some(Receipt {
            refers: id,
            outcome: None,
        }),
    ))
}

/// Returns whether a hold is a live registration of `principal`.
fn attends(hold: &Hold, principal: &Principal) -> bool {
    match hold {
        Hold::Live(live) => live.holder == Holder::Principal(principal.clone()),
        Hold::Ended(_) => false,
    }
}
