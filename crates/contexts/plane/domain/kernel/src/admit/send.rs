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
use crate::rules::gate;
use crate::rules::guards::{self, Guard};
use crate::saying::send::{self, Send, Sent};
use crate::saying::{stamp, task};
use crate::shape::act::Act;
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Grouped, Id, Measure, Name, Outcome, Time};
use crate::shape::machine::Receipt;
use crate::shape::parties::{Chain, Principal};
use crate::shape::rules::Scope;
use crate::shape::seats::{Breaks, Hold, Holder, Lease, Seat};

/// The words of the kinds of fact whose ids the plane makes for a send.
const MESSAGE: &str = "message";
const TASK: &str = "task";

pub mod approval;
mod gated;
mod pass;
mod under;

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
    let rules = round.read::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send));
    gated::reads(rules, round);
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
/// 3); what falls due on its author's chain, recorded first and carried whatever follows, an
/// author whose registration ended on the way refused `not_holder` (step 4); its address's role
/// (§3.1); the capacity it
/// names, a live hold of its seat, or refused with the nearest of those it holds (§2; step 5); its
/// parent and turn by §10's table, and the hold of its parent where it states a budget; the
/// guards in force, of which repeats refuses a message said again while the first is unattended
/// (§6.7); what its budget draws from the nearest budget at or above its parent (§1.5); and no
/// wake owed (§8.4, rule 7). Its task is stamped with its depth and its nearest budgets.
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
    if round.need::<kind::Role>(send.to.role.clone())?.is_none() {
        let roles = round.need::<kind::Roles>(())?;
        return Ok(missed("undeclared", nearest(&send.to.role, roles)));
    }
    let Some(lent) = lent else {
        return not_held(made, seat, fallen, round);
    };
    let parent = match under::parent(send, acting, now, round)? {
        Ok(parent) => parent,
        Err(refusal) => return Ok(refusal),
    };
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
    let (given, drawn) = match under::drawn(send, parent, round)? {
        Ok(drawn) => drawn,
        Err(refusal) => return Ok(refusal),
    };
    if let Some(waits) = gate::waits(rules).map_err(Stop::NotBuilt)? {
        let author = acting.author(&lent);
        let gating = gated::Gating {
            author,
            waits,
            parent,
            given,
            drawn,
        };
        return gated::admitted_gated(made, send, gating, now, round);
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
        budgets: given,
        parent: parent.map(|parent| task::id(parent).clone()),
        stamp: stamp::stamped(parent),
    };
    let (message, task) = (making.message.clone(), making.task.clone());
    let mut carried = drawn;
    carried.extend(
        making
            .budgets
            .iter()
            .map(|given| budget::given(task.clone(), given.clone())),
    );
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

/// Returns what fell due on the send's chain (§8.1, step 4): on its registration of the seat it is
/// made as, by that seat's role, and on the binding it names as its capacity, by its own; each end
/// returns to its seat each task it was the source of custody for. A send in the capacity of a
/// live binding whose lease work breaks is work under it, which starts its silence again (§3.2);
/// the kernel keeps no time of work yet, so that send stops as not built.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for work under a
/// binding whose lease work breaks, and for a lease broken by presence with a silence;
/// [`Stop::Fault`] for a chain whose roles are not declared.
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
        ) && !fallen.ended(&binding.id)
            && !fallen.ended(&acting.registration().id);
    }
    if worked {
        return Err(Stop::NotBuilt(NotBuilt(
            "work under a hold whose lease work breaks",
        )));
    }
    Ok(fallen)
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
