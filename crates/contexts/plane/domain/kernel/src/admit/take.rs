// SPDX-License-Identifier: Apache-2.0
//! A `take` of a seat (§3.1, §3.3, §8.1): in its taker's own name, a registration of an agent's
//! seat; or made as an agent's seat its taker attends, a binding of one other seat. Its checks
//! come in the order that §8.1's table gives a take, `undeclared`, `superseded`, `not_holder`,
//! `revoked`, `not_eligible`, `full`.
//!
//! A binding is built only as far as a take of one seat that lands at once, whose role states no
//! lease, term or delay, by a principal its role's plain eligibility admits: what else a binding
//! meets stops it as not built, in words that name it.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::entry::{admitted, entry, refused};
use crate::ledger::order::next;
use crate::parties::acting;
use crate::parties::capacity::InCapacity;
use crate::seats::take::{self, May, Take};
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Name, Time};
use crate::shape::machine::Receipt;
use crate::shape::parties::{Author, Principal};
use crate::shape::rules::Scope;
use crate::shape::seats::{Hold, Holder, Role};

/// The word of a hold, the kind of fact whose id the plane makes for a take.
const HOLD: &str = "hold";

/// Names every read the take needs once its id is looked up: the role, the chain at the seat it is
/// made as where it is made as one, the holds that cover the seat, whether its principal is
/// revoked, the holds begun at the seat, the revision and the hold's id; and, for an agent's
/// default eligibility, whether the seat is offered to it.
pub fn reads(made: &Made, take: &Take, principal: &Principal, round: &mut Round<'_>) {
    let role = round.read::<kind::Role>(take.seat.role.clone());
    if let Some(as_seat) = &made.seat {
        round.read::<kind::Chain>((principal.clone(), as_seat.clone(), None));
    }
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

/// Makes the take's checks and returns its verdict: a role not declared, the seat it is made as
/// attended (§2), a principal revoked (§10), a seat taken in a principal's own name that is not
/// an agent's, or made as a seat that is one, or a principal not eligible (§3.1, §3.2), what
/// falls due on the holds that cover the seat (§8.1, step 4), and a place free (§3.3, rule 2).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a take in a
/// capacity, of a role not declared, of a seat its taker already holds, where an end may fall
/// due, where it crosses another hold, where no place is free, and for what a binding meets
/// beyond what is built.
pub fn checks(
    made: &Made,
    take: &Take,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let not_built = |what: &'static str| Err(Stop::NotBuilt(NotBuilt(what)));
    if made.capacity.is_some() {
        return not_built("an act in a capacity");
    }
    let Some(role) = round.need::<kind::Role>(take.seat.role.clone())? else {
        return not_built("the nearest valid names of a role not declared");
    };
    let (holder, author) = match taker(made, take, principal, role, round)? {
        Ok(taker) => taker,
        Err(refusal) => return Ok(refusal),
    };
    let holders = round.need::<kind::Holders>(take.seat.clone())?;
    if !holders.is_empty() && (role.lease.is_some() || role.term.is_some()) {
        return not_built("what falls due on a hold that covers the place");
    }
    if holders.iter().any(|hold| holds(hold, &holder)) {
        return not_built(match holder {
            Holder::Principal(_) => "a take of a seat its principal already attends",
            Holder::Seat(_) => "a binding's renewal, of a seat its seat already holds",
        });
    }
    // A seat whose `places` has no upper end is never full: a take of it beside another hold
    // crosses that hold, and each holder's head is served a `crossing` (§4.6).
    if role.places.upper.is_none() && !holders.is_empty() {
        return not_built(
            "a take that crosses another hold, served to each holder as a `crossing`",
        );
    }
    if !take::free(role, holders, 1) {
        return not_built("a full seat's holders, in a refusal");
    }
    let begun = *round.need::<kind::Begun>(take.seat.clone())?;
    let at = *round.need::<kind::Revision>(())?;
    let id = round.need::<kind::Made>((Name(HOLD.into()), 1))?.clone();
    let hold = take::begun(
        id.clone(),
        holder,
        take.seat.clone(),
        role,
        begun,
        next(at),
        now,
    );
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

/// Who takes, and the author of the take: in a principal's own name, the principal, as the seat
/// it takes; made as a seat, that seat, by the principal that attends it.
type Taker = (Holder, Author);

/// Makes the checks of who takes, in §8.1's order for a take, and returns the holder and the
/// author of the take, or its refusal: the seat it is made as, attended (§2); a principal
/// revoked (§10); a seat taken in a principal's own name that is not an agent's, or made as a
/// seat that is an agent's (§3.1); and a principal that the role's eligibility admits (§3.2).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a binding
/// whose role names those eligible, and for one whose role states a lease, a term or a delay.
fn taker(
    made: &Made,
    take: &Take,
    principal: &Principal,
    role: &Role,
    round: &mut Round<'_>,
) -> Result<Result<Taker, Verdict>, Stop> {
    let taker = match &made.seat {
        None => (
            Holder::Principal(principal.clone()),
            Author::Principal {
                principal: principal.clone(),
                seat: take.seat.clone(),
                capacity: None,
                chain: Vec::new(),
            },
        ),
        Some(as_seat) => {
            let found = round.need::<kind::Chain>((principal.clone(), as_seat.clone(), None))?;
            let Some(attending) = acting::attending(principal, as_seat, found.as_ref())? else {
                return Ok(Err(refused("not_holder", None)));
            };
            (
                Holder::Seat(as_seat.clone()),
                attending.author(&InCapacity::Alone),
            )
        }
    };
    let scope = Scope::Space(made.space.clone());
    if *round.need::<kind::Revoked>((principal.clone(), scope))? {
        return Ok(Err(refused("revoked", None)));
    }
    if role.keys == made.seat.is_some() {
        return Ok(Err(refused("not_eligible", None)));
    }
    let eligible = match take::may(role, principal) {
        May::Take => true,
        May::IfOffered => *round.need::<kind::Offered>((take.seat.clone(), principal.clone()))?,
        May::Not if made.seat.is_some() => {
            return Err(Stop::NotBuilt(NotBuilt(
                "who may bind, where the role names those eligible",
            )));
        }
        May::Not => false,
    };
    if !eligible {
        return Ok(Err(refused("not_eligible", None)));
    }
    if made.seat.is_some() && (role.lease.is_some() || role.term.is_some() || role.delay.is_some())
    {
        return Err(Stop::NotBuilt(NotBuilt(
            "a binding whose role states a lease, a term or a delay",
        )));
    }
    Ok(Ok(taker))
}

/// Returns whether a hold is a live hold of `holder`.
fn holds(hold: &Hold, holder: &Holder) -> bool {
    match hold {
        Hold::Live(live) => live.holder == *holder,
        Hold::Ended(_) => false,
    }
}
