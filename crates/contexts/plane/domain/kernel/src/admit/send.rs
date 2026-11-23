// SPDX-License-Identifier: Apache-2.0
//! A `send`, to one seat or to a selection (§4.2, §4.7, §8.1): its checks in §8.1's order, the
//! seat it is made as, what falls due on its author's chain, its lookups, its shape, its parent and
//! turn, the guards, its budget, its wake, and the work it is under the binding it names (§3.2);
//! and what it opens, a task for each copy at its address or at each address of its selection
//! and, under a line, their set (`opens`). A send about a fact is first decided by `joined`, which
//! says whether it joins a task, and opens none, or opens its own.
//!
//! A send to a selection meets each check once for each address, in the order its seats are
//! stated, and the first address that refuses refuses it whole. It states no capacity, is about no
//! fact and is gated by no rule, which the reference model's send to a selection takes none of:
//! each stops it as not built.

use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due;
use crate::admit::entry::{missed, refused};
use crate::admit::nearest::nearest;
use crate::admit::send::opens::{MESSAGE, SET, TASK};
use crate::ledger::meter;
use crate::parties::acting::{self, Attending};
use crate::parties::capacity::{self, InCapacity};
use crate::rules::gate;
use crate::rules::guards::{self, Guard};
use crate::saying::send::{self as said, Addressed, Send};
use crate::saying::{copies, selection};
use crate::seats::work;
use crate::shape::act::Act;
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Grouped, Id, Measure, Name, Time};
use crate::shape::parties::{Chain, Principal};
use crate::shape::rules::Scope;
use crate::shape::seats::{Hold, Holder, Role, Seat, Worked};

pub mod approval;
mod gated;
mod joined;
mod opens;
mod pass;
mod under;

/// Names every read the send needs once its id is looked up: the chain at the seat it is made
/// as, in the capacity it names, the roles of that seat and of each address, the rules that may
/// match, its group of the repeats guard at each address, each meter its budget names that is not
/// built in, the holds of each address, the revision and the ids it makes; then, from those
/// answers, the turn its registration has open at the seat, what its capacity needs, the door of
/// each registration at each address, and what `ahead` names; and, for a send about a fact to one
/// seat, what `joined` needs.
pub fn reads(made: &Made, send: &Send, principal: &Principal, now: Time, round: &mut Round<'_>) {
    let Some(seat) = &made.seat else {
        return;
    };
    if let (Some(about), Addressed::Seat(_)) = (&send.about, &send.to) {
        joined::reads(made, about, principal, round);
    }
    let chain = round.read::<kind::Chain>((principal.clone(), seat.clone(), made.capacity.clone()));
    let held = round.read::<kind::Role>(seat.role.clone());
    if let (Some(Some(chain)), Some(Some(held))) = (chain, held) {
        due::reads(held, &[Hold::Live(chain.registration.clone())], round);
    }
    ahead(send, round);
    let rules = round.read::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send));
    gated::reads(rules, round);
    for to in apart(&send.to) {
        round.read::<kind::Measure>(repeats(seat, to, send, now));
    }
    for (named, _) in send
        .budget
        .iter()
        .filter(|(named, _)| !meter::built_in(named))
    {
        round.read::<kind::Meter>(named.clone());
    }
    let holders: Vec<_> = apart(&send.to)
        .iter()
        .map(|to| round.read::<kind::Holders>(to.clone()))
        .collect();
    round.read::<kind::Revision>(());
    round.read::<kind::Made>((Name(MESSAGE.into()), 1));
    round.read::<kind::Made>((Name(TASK.into()), 1));
    if let Some(Some(chain)) = chain {
        round.read::<kind::OpenTurn>((chain.registration.id.clone(), seat.clone()));
        lent(made, seat, chain, round);
    }
    for registration in holders
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(registration)
    {
        round.read::<kind::Door>(registration.clone());
    }
}

/// Returns the addresses whose own reads a send names in its first half: its one seat, or each
/// seat of a selection that names none twice and is within the line on its size; none of a
/// selection that is refused, or stops, before any address's own check (§4.7, §8.1).
fn apart(to: &Addressed) -> &[Seat] {
    match to {
        Addressed::Seat(seat) => core::slice::from_ref(seat),
        Addressed::Selection(seats)
            if selection::repeated(seats) || guards::past_selections(seats.len()) =>
        {
            &[]
        }
        Addressed::Selection(seats) => seats,
    }
}

/// Names the reads of whom a send is to, by its addresses' roles: every role's name where one is
/// not declared; and, where each is declared and the send's shape lets it open its tasks, the id of
/// each task past the first, the id of its set where it states a line, and a selection's digest.
fn ahead(send: &Send, round: &mut Round<'_>) {
    let mut opens = !apart(&send.to).is_empty();
    for to in said::addresses(&send.to) {
        match round.read::<kind::Role>(to.role.clone()) {
            Some(None) => {
                round.read::<kind::Roles>(());
                opens = false;
            }
            Some(Some(addressed)) => {
                opens &= !copies::more_than_places(send.copies, addressed.places);
            }
            None => opens = false,
        }
    }
    if !opens {
        return;
    }
    for n in 2..=said::tasks(send) {
        round.read::<kind::Made>((Name(TASK.into()), n));
    }
    if send.set.is_some() {
        round.read::<kind::Made>((Name(SET.into()), 1));
    }
    match &send.to {
        Addressed::Seat(_) => {}
        Addressed::Selection(seats) => {
            round.read::<kind::Digest>(seats.clone());
        }
    }
}

/// Makes the send's checks and returns its verdict: the seat it is made as, attended (§2, step
/// 3); what falls due on its author's chain, recorded first and carried whatever follows, an
/// author whose registration ended on the way refused `not_holder` (step 4); each address's role
/// (§3.1); the capacity it names, a live hold of its seat, or refused with the nearest of those it
/// holds (§2; step 5); its shape, a selection's repeated seats and then its size, its copies
/// against the places of its address, then its line (§4.7); its parent and turn by §10's table,
/// and the hold of its parent where it states a budget; the guards in force, of which repeats
/// refuses a message said again to an address while the first is unattended there, a message
/// counting once whatever its copies (§6.7); what its budget draws, for every task, from the
/// nearest budget at or above its parent (§1.5); and no wake owed at any address (§8.4, rule 7).
/// Each of its tasks is stamped with its depth and its nearest budgets. Admitted in the capacity of
/// a binding, it is work under it, which its verdict keeps (§3.2). A send about a fact is first
/// decided by `joined`, and goes on here only where it opens a task of its own.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] at each check of
/// §8.1 that a send meets and that is not built here, and for a send to a selection in a capacity
/// it names or about a fact.
pub fn checks(
    made: &Made,
    send: &Send,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    unbuilt(made, send)?;
    if let (Some(about), Addressed::Seat(to)) = (&send.about, &send.to)
        && let Some(decided) = joined::checks(made, send, to, about, principal, now, round)?
    {
        return Ok(decided);
    }
    let Some(seat) = made.seat.as_ref() else {
        return Ok(refused("not_holder", None));
    };
    let found =
        round.need::<kind::Chain>((principal.clone(), seat.clone(), made.capacity.clone()))?;
    let Some(acting) = acting::attending(principal, seat, found.as_ref())? else {
        return Ok(refused("not_holder", None));
    };
    let lent = capacity::held(&acting, made.capacity.as_ref())?;
    let fallen = due(&acting, lent.as_ref(), now, round)?;
    if fallen.ended(&acting.registration().id) {
        return Ok(fallen.carried(refused("not_holder", None)));
    }
    let lent = lent.filter(|lent| match lent {
        InCapacity::Held {
            named: _,
            binding,
            seat: _,
        } => !fallen.ended(&binding.id),
        InCapacity::Alone => true,
    });
    let decided = decided(made, send, &acting, lent, &fallen, now, round)?;
    Ok(fallen.carried(decided))
}

/// Stops a send to a selection that names a capacity, or that is about a fact, as not built: the
/// reference model's send to a selection takes neither (§4.7).
///
/// # Errors
///
/// [`Stop::NotBuilt`] for each.
fn unbuilt(made: &Made, send: &Send) -> Result<(), Stop> {
    let not_built = |what: &'static str| Err(Stop::NotBuilt(NotBuilt(what)));
    match (&send.to, &made.capacity, &send.about) {
        (Addressed::Selection(_), Some(_), _) => {
            not_built("a send to a selection in a capacity it names (§4.7)")
        }
        (Addressed::Selection(_), None, Some(_)) => {
            not_built("a send to a selection about a fact (§4.7)")
        }
        (Addressed::Selection(_), None, None) | (Addressed::Seat(_), _, _) => Ok(()),
    }
}

/// Makes the send's checks after what fell due on its chain, and returns its verdict: the rest of
/// [`checks`], a capacity whose binding ended on the way being no live hold (`capacity_ended`). Its
/// entry takes the place after the revision read: any end on its chain refuses a send, so one that
/// is admitted had nothing fall due on its way.
///
/// # Errors
///
/// As [`checks`].
fn decided(
    made: &Made,
    send: &Send,
    acting: &Attending<'_>,
    lent: Option<InCapacity<'_>>,
    fallen: &due::Fallen,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let not_built = |what: &'static str| Err(Stop::NotBuilt(NotBuilt(what)));
    let seat = acting.seat();
    if let Some(refusal) = undeclared(send, round)? {
        return Ok(refusal);
    }
    let Some(lent) = lent else {
        return not_held(made, seat, fallen, round);
    };
    if let Some(refusal) = opens::shaped(send, round)? {
        return Ok(refusal);
    }
    let parent = match under::parent(send, acting, now, round)? {
        Ok(parent) => parent,
        Err(refusal) => return Ok(refusal),
    };
    let rules = round.need::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send))?;
    for guard in guards::met(rules).map_err(Stop::NotBuilt)? {
        if let Some(why) = guards::not_built(guard) {
            return Err(Stop::NotBuilt(why));
        }
        if guard == Guard::Repeats && repeated(seat, send, now, round)? {
            return Ok(refused("repeat", Some(Guard::Repeats.name())));
        }
    }
    let (given, drawn) = match under::drawn(send, parent, round)? {
        Ok(drawn) => drawn,
        Err(refusal) => return Ok(refusal),
    };
    if let Some(waits) = gate::waits(rules).map_err(Stop::NotBuilt)? {
        let to = match &send.to {
            Addressed::Seat(to) => to,
            Addressed::Selection(_) => {
                return not_built(
                    "a gated send to a selection, whose pass opens a task at each seat",
                );
            }
        };
        if send.about.is_some() {
            return not_built("a gated send about a fact, whose pass opens a task about it");
        }
        if send.copies != 1 {
            return not_built("a gated send of several copies, whose pass opens a task for each");
        }
        let author = acting.author(&lent);
        let gating = gated::Gating {
            to,
            author,
            waits,
            parent,
            given,
            drawn,
        };
        return gated::admitted_gated(made, send, gating, now, round);
    }
    for to in said::addresses(&send.to) {
        let holders = round.need::<kind::Holders>(to.clone())?;
        for registration in holders.iter().filter_map(registration) {
            if round.need::<kind::Door>(registration.clone())?.is_some() {
                return not_built("a wake, where a registration at the address has a door");
            }
        }
    }
    let author = acting.author(&lent);
    let mut verdict = opens::opened(made, send, seat, author, (parent, given, drawn), now, round)?;
    verdict.worked = worked(&lent, now, round)?;
    Ok(verdict)
}

/// Returns the refusal of a send to an address whose role is not declared, with the nearest
/// declared roles, at the first such address in the order stated (§3.1, §8.1); none where each is.
///
/// # Errors
///
/// [`Stop::Ask`] where a role, or every role's name, is not known.
fn undeclared(send: &Send, round: &mut Round<'_>) -> Result<Option<Verdict>, Stop> {
    for to in said::addresses(&send.to) {
        if round.need::<kind::Role>(to.role.clone())?.is_none() {
            let roles = round.need::<kind::Roles>(())?;
            return Ok(Some(missed("undeclared", nearest(&to.role, roles))));
        }
    }
    Ok(None)
}

/// Returns whether the send is past the repeats guard at any of its addresses: the same message,
/// from the seat it is made as to that address, still unattended there (§6.7).
///
/// # Errors
///
/// [`Stop::Ask`] where a count it rests on is not known.
fn repeated(seat: &Seat, send: &Send, now: Time, round: &mut Round<'_>) -> Result<bool, Stop> {
    for to in said::addresses(&send.to) {
        if guards::past(*round.need::<kind::Measure>(repeats(seat, to, send, now))?) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The key of the send's group of the repeats guard at the address `to`, at `now`: what it says,
/// about what (§6.7).
fn repeats(seat: &Seat, to: &Seat, send: &Send, now: Time) -> (Measure, Vec<Grouped>, Time) {
    (
        guards::repeats(),
        guards::group(seat, to, &send.content, send.about.as_ref()),
        now,
    )
}

/// Names the reads that the capacity a send names needs once its chain is known: the role of the
/// binding found, for what falls due on it; or, where none is found and the send is to be refused,
/// the holds its seat does hold.
fn lent(made: &Made, seat: &Seat, chain: &Chain, round: &mut Round<'_>) {
    if made.capacity.is_none() {
        return;
    }
    match &chain.binding {
        Some(binding) => {
            if let Some(Some(role)) =
                round.read::<kind::Role>(crate::seats::region::of(&binding.region).1.clone())
            {
                due::reads(role, &[Hold::Live(binding.clone())], round);
            }
        }
        None => {
            round.read::<kind::Held>(seat.clone());
        }
    }
}

/// Returns what fell due on the send's chain (§8.1, step 4): on its registration of the seat it is
/// made as, by that seat's role, and on the binding it names as its capacity, by its own; each end
/// returns to its seat each task it was the source of custody for.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a lease broken
/// by presence with a silence; [`Stop::Fault`] for a chain whose roles are not declared.
fn due(
    acting: &Attending<'_>,
    lent: Option<&InCapacity<'_>>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<due::Fallen, Stop> {
    let at = *round.need::<kind::Revision>(())?;
    let Some(held) = round.need::<kind::Role>(acting.seat().role.clone())? else {
        return Err(Stop::Fault(Fault(
            "a chain at a seat whose role is not declared",
        )));
    };
    let registration = [Hold::Live(acting.registration().clone())];
    let mut fallen = due::fallen(held, &registration, due::Fallen::default(), at, now, round)?;
    if let Some(InCapacity::Held {
        named: _,
        binding,
        seat: bound,
    }) = lent
    {
        let role = bound_role(bound, round)?;
        let bound = [Hold::Live((*binding).clone())];
        fallen = due::fallen(role, &bound, fallen, at, now, round)?;
    }
    Ok(fallen)
}

/// Returns what the plane keeps of an admitted send in the capacity of a binding, whatever its
/// role's lease: work under it, which breaks the silence of a lease that work breaks (§3.2). A
/// send in no capacity keeps none.
///
/// # Errors
///
/// [`Stop::Ask`] where the binding's role is not known; [`Stop::Fault`] for a capacity at a seat
/// whose role is not declared.
fn worked(lent: &InCapacity<'_>, now: Time, round: &mut Round<'_>) -> Result<Option<Worked>, Stop> {
    match lent {
        InCapacity::Held {
            named: _,
            binding,
            seat,
        } => Ok(Some(work::kept(bound_role(seat, round)?, binding, now))),
        InCapacity::Alone => Ok(None),
    }
}

/// Returns the declaration of the role of the seat a send's capacity binds.
///
/// # Errors
///
/// [`Stop::Ask`] where it is not known; [`Stop::Fault`] for a seat whose role is not declared.
fn bound_role<'r>(bound: &Seat, round: &mut Round<'r>) -> Result<&'r Role, Stop> {
    round
        .need::<kind::Role>(bound.role.clone())?
        .as_ref()
        .ok_or(Stop::Fault(Fault(
            "a capacity at a seat whose role is not declared",
        )))
}

/// Returns the refusal of a send whose capacity is no live hold of the seat it is made as:
/// `capacity_ended`, with the nearest of the holds that seat does hold, those that ended on its
/// way left out (§2; §8.1).
fn not_held(
    made: &Made,
    seat: &Seat,
    fallen: &due::Fallen,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let Some(named) = &made.capacity else {
        return Err(Stop::Fault(Fault(
            "a capacity not held, where the send names none",
        )));
    };
    let held: Vec<Hold> = round
        .need::<kind::Held>(seat.clone())?
        .iter()
        .filter(|hold| match hold {
            Hold::Live(live) => !fallen.ended(&live.id),
            Hold::Ended(_) => true,
        })
        .cloned()
        .collect();
    let valid = capacity::valid(named, seat, &held);
    Ok(missed(
        "capacity_ended",
        nearest(&capacity::missed(named), &valid),
    ))
}

/// Returns the id of a live registration among the holds of an address.
fn registration(hold: &Hold) -> Option<&Id> {
    match hold {
        Hold::Live(live) => match live.holder {
            Holder::Principal(_) => Some(&live.id),
            Holder::Seat(_) => None,
        },
        Hold::Ended(_) => None,
    }
}
