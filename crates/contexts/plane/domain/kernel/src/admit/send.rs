// SPDX-License-Identifier: Apache-2.0
//! A `send` to one seat (§4.2, §8.1): its checks in §8.1's order, the seat it is made as, its
//! lookups, what falls due on its author's chain, its parent and turn, the guards, its budget,
//! and its wake.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due;
use crate::admit::entry::{admitted, entry, missed, refused};
use crate::admit::nearest::nearest;
use crate::ledger::{budget, meter};
use crate::parties::acting::{self, Attending};
use crate::parties::capacity::{self, InCapacity};
use crate::rules::guards::{self, Guard};
use crate::saying::send::{self, Send, Sent};
use crate::shape::act::Act;
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Budget, Fact, Grouped, Id, Measure, Name, Outcome, Time};
use crate::shape::machine::Receipt;
use crate::shape::parties::{Chain, Principal};
use crate::shape::rules::Scope;
use crate::shape::seats::{Breaks, Hold, Holder, Lease, Seat};

/// The words of the kinds of fact whose ids the plane makes for a send.
const MESSAGE: &str = "message";
const TASK: &str = "task";

/// Names every read the send needs once its id is looked up: the chain at the seat it is made
/// as, in the capacity it names, both roles, the rules that may match, its group of the repeats
/// guard, each meter its budget names that is not built in, the holds of its address, the
/// revision and the ids it makes; then, from those answers, the turn its registration has open
/// at the seat, what its capacity needs, and the door of each registration at the address.
pub fn reads(made: &Made, send: &Send, principal: &Principal, now: Time, round: &mut Round<'_>) {
    let Some(seat) = &made.seat else {
        return;
    };
    let chain = round.read::<kind::Chain>((principal.clone(), seat.clone(), made.capacity.clone()));
    let held = round.read::<kind::Role>(seat.role.clone());
    if let (Some(Some(chain)), Some(Some(held))) = (chain, held) {
        due::reads(held, &[Hold::Live(chain.registration.clone())], round);
    }
    if let Some(None) = round.read::<kind::Role>(send.to.role.clone()) {
        round.read::<kind::Roles>(());
    }
    round.read::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send));
    round.read::<kind::Measure>(repeats(seat, send, now));
    for (named, _) in send
        .budget
        .iter()
        .filter(|(named, _)| !meter::built_in(named))
    {
        round.read::<kind::Meter>(named.clone());
    }
    let holders = round.read::<kind::Holders>(send.to.clone());
    round.read::<kind::Revision>(());
    round.read::<kind::Made>((Name(MESSAGE.into()), 1));
    round.read::<kind::Made>((Name(TASK.into()), 1));
    if let Some(Some(chain)) = chain {
        round.read::<kind::OpenTurn>((chain.registration.id.clone(), seat.clone()));
        lent(made, seat, chain, round);
    }
    for registration in holders.into_iter().flatten().filter_map(registration) {
        round.read::<kind::Door>(registration.clone());
    }
}

/// Makes the send's checks and returns its verdict: the seat it is made as, attended (§2, step
/// 3); what falls due on its author's chain (step 4); its address's role (§3.1); the capacity it
/// names, a live hold of its seat, or refused with the nearest of those it holds (§2; step 5); no turn open
/// at its seat, so no parent (§10); the guards in force, of which repeats refuses a message said
/// again while the first is unattended (§6.7); and no wake owed (§8.4, rule 7).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] at each check of
/// §8.1 that a send meets and that is not built here.
pub fn checks(
    made: &Made,
    send: &Send,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let not_built = |what: &'static str| Err(Stop::NotBuilt(NotBuilt(what)));
    let Some(seat) = &made.seat else {
        return Ok(refused("not_holder", None));
    };
    let found =
        round.need::<kind::Chain>((principal.clone(), seat.clone(), made.capacity.clone()))?;
    let Some(acting) = acting::attending(principal, seat, found.as_ref())? else {
        return Ok(refused("not_holder", None));
    };
    let lent = capacity::held(&acting, made.capacity.as_ref())?;
    due(&acting, lent.as_ref(), now, round)?;
    if round.need::<kind::Role>(send.to.role.clone())?.is_none() {
        let roles = round.need::<kind::Roles>(())?;
        return Ok(missed("undeclared", nearest(&send.to.role, roles)));
    }
    let Some(lent) = lent else {
        return not_held(made, seat, round);
    };
    let open = (acting.registration().id.clone(), seat.clone());
    if round.need::<kind::OpenTurn>(open)?.is_some() {
        return not_built("a send while its registration has a turn open at its seat");
    }
    let rules = round.need::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send))?;
    for guard in guards::met(rules).map_err(Stop::NotBuilt)? {
        if let Some(why) = guards::not_built(guard) {
            return Err(Stop::NotBuilt(why));
        }
        if guard == Guard::Repeats
            && guards::past(*round.need::<kind::Measure>(repeats(seat, send, now))?)
        {
            return Ok(refused("repeat", Some(Guard::Repeats.name())));
        }
    }
    if let Some(refusal) = undeclared(send, round)? {
        return Ok(refusal);
    }
    let holders = round.need::<kind::Holders>(send.to.clone())?;
    for registration in holders.iter().filter_map(registration) {
        if round.need::<kind::Door>(registration.clone())?.is_some() {
            return not_built("a wake, where a registration at the address has a door");
        }
    }
    let at = *round.need::<kind::Revision>(())?;
    let making = Sent {
        act: made.id.clone(),
        author: acting.author(&lent),
        sender: seat.clone(),
        message: round.need::<kind::Made>((Name(MESSAGE.into()), 1))?.clone(),
        task: round.need::<kind::Made>((Name(TASK.into()), 1))?.clone(),
        budgets: given(send),
    };
    let (message, task) = (making.message.clone(), making.task.clone());
    let carried = making
        .budgets
        .iter()
        .map(|given| budget::given(task.clone(), given.clone()))
        .collect();
    let opened = send::opened(send, making, now);
    let mut verdict = admitted(
        entry(made, acting.author(&lent), at, now, &[&message, &task]),
        vec![Fact::Message(opened.message), Fact::Task(opened.task)],
        vec![opened.served],
        Some(Receipt {
            refers: task,
            outcome: Some(Outcome::Admitted),
        }),
    );
    verdict.budgets = carried;
    Ok(verdict)
}

/// Returns the refusal of a send whose budget names a meter that is neither built in nor
/// declared (§1.5), the meters in the order it names them; none where each may be named.
fn undeclared(send: &Send, round: &mut Round<'_>) -> Result<Option<Verdict>, Stop> {
    for (named, _) in send
        .budget
        .iter()
        .filter(|(named, _)| !meter::built_in(named))
    {
        let declared = round.need::<kind::Meter>(named.clone())?;
        if let Err(why) = meter::named(named, declared.as_deref()) {
            return Ok(Some(refused(why.code(), None)));
        }
    }
    Ok(None)
}

/// Returns the budget a send to one seat gives its task on each meter it names (§1.5). The
/// nearest budget above is that of the task its turn fetched; a send that names no turn, the one
/// this admission takes, draws on nothing, so nothing bounds what it gives, and each budget is
/// stamped as drawn on none.
fn given(send: &Send) -> Vec<Budget> {
    send.budget
        .iter()
        .map(|(named, amount)| Budget {
            meter: named.clone(),
            amount: *amount,
            drawn_on: None,
        })
        .collect()
}

/// The key of the send's group of the repeats guard, at `now`.
fn repeats(seat: &Seat, send: &Send, now: Time) -> (Measure, Vec<Grouped>, Time) {
    (
        guards::repeats(),
        guards::group(seat, &send.to, &send.content, None),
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

/// Holds that nothing has fallen due on the send's chain (§8.1, step 4): its registration of the
/// seat it is made as, by that seat's role, and the binding it names as its capacity, by its own.
/// An end there returns to its seat each task it was the source of custody for, which is the
/// section on saying's to build; so where one has fallen due the send stops as not built. A send
/// in the capacity of a binding whose lease work breaks is work under it, which starts its
/// silence again (§3.2); the kernel keeps no time of work yet, so that send stops as not built.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] where something
/// has fallen due, and for work under a binding whose lease work breaks; [`Stop::Fault`] for a
/// chain whose roles are not declared.
fn due(
    acting: &Attending<'_>,
    lent: Option<&InCapacity<'_>>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<(), Stop> {
    let at = *round.need::<kind::Revision>(())?;
    let Some(held) = round.need::<kind::Role>(acting.seat().role.clone())? else {
        return Err(Stop::Fault(Fault(
            "a chain at a seat whose role is not declared",
        )));
    };
    let registration = [Hold::Live(acting.registration().clone())];
    let mut fallen = due::fallen(held, &registration, due::Fallen::default(), at, now, round)?;
    let mut worked = false;
    if let Some(InCapacity::Held {
        named: _,
        binding,
        seat: bound,
    }) = lent
    {
        let Some(role) = round.need::<kind::Role>(bound.role.clone())? else {
            return Err(Stop::Fault(Fault(
                "a capacity at a seat whose role is not declared",
            )));
        };
        let bound = [Hold::Live((*binding).clone())];
        fallen = due::fallen(role, &bound, fallen, at, now, round)?;
        worked = matches!(
            role.lease,
            Some(Lease {
                breaks: Breaks::Work,
                silence: _,
            })
        );
    }
    if !fallen.due.is_empty() {
        return Err(Stop::NotBuilt(NotBuilt(
            "what falls due on the author's chain, and the custody its end returns",
        )));
    }
    if worked {
        return Err(Stop::NotBuilt(NotBuilt(
            "work under a hold whose lease work breaks",
        )));
    }
    Ok(())
}

/// Returns the refusal of a send whose capacity is no live hold of the seat it is made as:
/// `capacity_ended`, with the nearest of the holds that seat does hold (§2; §8.1).
fn not_held(made: &Made, seat: &Seat, round: &mut Round<'_>) -> Result<Verdict, Stop> {
    let Some(named) = &made.capacity else {
        return Err(Stop::Fault(Fault(
            "a capacity not held, where the send names none",
        )));
    };
    let held = round.need::<kind::Held>(seat.clone())?;
    let valid = capacity::valid(named, seat, held);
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
