// SPDX-License-Identifier: Apache-2.0
//! What every act on a task shares (§4.4, §4.5, §8.1): the seat it is made as, attended; what
//! falls due on its chain, on the binding of the task's seat it holds and on the task, recorded
//! first and in that order (step 4; §8.2); the hold of the task's seat its author holds, its
//! registration at an agent's seat or the binding its seat holds of a seat that parties hold,
//! with the work an act under that hold keeps (§3.2); how it stands to the task; its
//! author, in the capacity of the task's seat where that is another; and what an ending moves,
//! with the plane's entries that follow it.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due;
use crate::admit::entry::{reaction, refused};
use crate::ledger::budget::{self, Moved};
use crate::ledger::order::next;
use crate::parties::acting::{self, Attending};
use crate::parties::capacity::{self, InCapacity};
use crate::saying::ending;
use crate::saying::on::{self, Stands};
use crate::saying::task;
use crate::seats::work;
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Bookmark, Carried, Entry, Fact, Id, Meter, Name, Time};
use crate::shape::machine::Reaction;
use crate::shape::parties::{Author, Capacity, Principal};
use crate::shape::seats::{Hold, Live, Seat, Worked};
use crate::shape::task::{Ending, Task};
use crate::shape::turn::Served;

pub mod fallen;
pub mod holding;

use crate::admit::task::fallen::{chained, expire, named};

/// An act on a task as admission finds it: who makes it, as which seat, under which registration,
/// the task as what fell due on its way leaves it, the hold of its seat that the author holds, how
/// the author stands to it, the author its entries record, and what fell due.
#[derive(Clone, Debug)]
pub struct On<'a> {
    /// The principal.
    pub principal: &'a Principal,
    /// The seat it acts as, an agent's.
    pub seat: &'a Seat,
    /// The registration by which it attends that seat.
    pub registration: &'a Live,
    /// The task, as what fell due on the act's way leaves it.
    pub task: Task,
    /// The hold of the task's seat its author holds, where it holds one.
    pub hold: Option<&'a Live>,
    /// What the plane keeps of an act admitted under that hold, whatever its role's lease: work
    /// under it, which breaks the silence of a lease that work breaks (§3.2).
    pub worked: Option<Worked>,
    /// How the author stands to the task.
    pub stands: Stands,
    /// The author its entries record.
    pub author: Author,
    /// What fell due on the act's way, which its verdict carries first (§8.1, step 4).
    pub fallen: due::Fallen,
}

/// Names the reads an act on the task `id` needs once its id is looked up: the chain at the seat
/// it is made as, its role and what falls due on its registration, the task and the revision; and
/// once the task is known, the copies its message opened where nobody holds it, for a take the act
/// may land (§4.7), and, where its seat is another, the chain in the capacity of that seat, its
/// role, and what falls due on the binding found there.
pub fn reads(made: &Made, principal: &Principal, id: &Id, round: &mut Round<'_>) {
    let Some(seat) = &made.seat else {
        return;
    };
    due::chained(made, principal, round);
    let found = round.read::<kind::Task>(id.clone());
    round.read::<kind::Revision>(());
    if let Some(Some(found)) = found
        && task::open(found)
        && task::custody(found).is_none()
    {
        round.read::<kind::Copies>(task::message(found).clone());
    }
    if let Some(Some(found)) = found
        && task::to(found) != seat
    {
        let to = task::to(found).clone();
        let role = round.read::<kind::Role>(to.role.clone());
        let chain =
            round.read::<kind::Chain>((principal.clone(), seat.clone(), Some(Capacity::Seat(to))));
        if let (Some(Some(role)), Some(Some(chain))) = (role, chain)
            && let Some(binding) = &chain.binding
        {
            due::reads(role, &[Hold::Live(binding.clone())], round);
        }
    }
}

/// Makes the checks every act on the task `id` shares, in §8.1's order, and returns what it finds,
/// or the act's refusal: the seat it is made as, attended (§2, step 3; `not_holder`); what falls
/// due on the author's registration, on the binding of the task's seat among its chain and on the
/// task, in that order (step 4; §8.2), an author whose registration ended on the way refused
/// `not_holder` with those ends and the task's own; and the hold of the task's seat, its author's
/// registration or a binding still live, with the work an act under it keeps.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for an act on a
/// task in a capacity it names, and for a task that does not exist; [`Stop::Fault`] for a seat
/// whose role is not declared.
pub fn on<'a, 'r: 'a>(
    made: &'a Made,
    principal: &'a Principal,
    id: &Id,
    now: Time,
    round: &mut Round<'r>,
) -> Result<Result<On<'a>, crate::shape::ask::Verdict>, Stop> {
    let attending = match acting(made, principal, round)? {
        Ok(attending) => attending,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let seat = attending.seat();
    let at = *round.need::<kind::Revision>(())?;
    let mut fallen = chained(&attending, at, now, round)?;
    let found = named(id, &fallen, round)?;
    if fallen.ended(&attending.registration().id) {
        let (_, fallen) = expire(found, fallen, at, now, round)?;
        return Ok(Err(fallen.carried(refused("not_holder", None))));
    }
    let to = task::to(&found).clone();
    let (hold, worked) = if to == *seat {
        let registration = attending.registration();
        let role = declared(seat, round)?;
        (
            Some(registration),
            Some(work::kept(role, registration, now)),
        )
    } else {
        match bound(principal, seat, &to, round)? {
            Some(binding) => {
                let role = declared(&to, round)?;
                let bound = [Hold::Live(binding.clone())];
                fallen = due::fallen(role, &bound, fallen, at, now, round)?;
                if fallen.ended(&binding.id) {
                    (None, None)
                } else {
                    (Some(binding), Some(work::kept(role, binding, now)))
                }
            }
            None => (None, None),
        }
    };
    let found = named(id, &fallen, round)?;
    let (found, fallen) = expire(found, fallen, at, now, round)?;
    let stands = on::stands(&found, principal, seat, hold);
    Ok(Ok(On {
        principal,
        seat,
        registration: attending.registration(),
        task: found,
        hold,
        worked,
        stands,
        author: Author::Principal {
            principal: principal.clone(),
            seat: seat.clone(),
            capacity: (to != *seat).then(|| Capacity::Seat(to.clone())),
            chain: Vec::new(),
        },
        fallen,
    }))
}

/// Names the reads of the seat an act is made as: the chain there, in no capacity, and its role.
pub fn seat_reads(made: &Made, principal: &Principal, round: &mut Round<'_>) {
    if let Some(seat) = &made.seat {
        round.read::<kind::Chain>((principal.clone(), seat.clone(), None));
        round.read::<kind::Role>(seat.role.clone());
    }
}

/// Returns the author of an act made as a seat, in no capacity it names, where it attends that
/// seat, or the act's refusal `not_holder` (§2; §8.1, step 3).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for an act in a
/// capacity it names.
pub fn acting<'a, 'r: 'a>(
    made: &'a Made,
    principal: &'a Principal,
    round: &mut Round<'r>,
) -> Result<Result<Attending<'a>, crate::shape::ask::Verdict>, Stop> {
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act in a capacity it names, on a task or a turn",
        )));
    }
    let Some(seat) = made.seat.as_ref() else {
        return Ok(Err(refused("not_holder", None)));
    };
    match attends(principal, seat, round)? {
        Some(attending) => Ok(Ok(attending)),
        None => Ok(Err(refused("not_holder", None))),
    }
}

/// Returns the author that `principal` is as `seat`, where it attends it (§2; §8.1, step 3). What
/// falls due on its chain is its caller's to record, where the caller is an act (step 4).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a chain at a seat
/// whose role is not declared.
pub fn attends<'a, 'r: 'a>(
    principal: &'a Principal,
    seat: &'a Seat,
    round: &mut Round<'r>,
) -> Result<Option<Attending<'a>>, Stop> {
    let found = round.need::<kind::Chain>((principal.clone(), seat.clone(), None))?;
    let Some(attending) = acting::attending(principal, seat, found.as_ref())? else {
        return Ok(None);
    };
    if round.need::<kind::Role>(seat.role.clone())?.is_none() {
        return Err(Stop::Fault(Fault(
            "a chain at a seat whose role is not declared",
        )));
    }
    Ok(Some(attending))
}

/// Returns the declaration of the role of `seat`.
///
/// # Errors
///
/// [`Stop::Ask`] where it is not known; [`Stop::Fault`] for a seat whose role is not declared.
fn declared<'r>(seat: &Seat, round: &mut Round<'r>) -> Result<&'r crate::shape::seats::Role, Stop> {
    round
        .need::<kind::Role>(seat.role.clone())?
        .as_ref()
        .ok_or(Stop::Fault(Fault("a seat whose role is not declared")))
}

/// Returns the live binding that `seat`, attended by `principal`, holds and whose region covers
/// `to`, where it holds one: how a holder of a seat that parties hold holds a task there, a hold
/// of a seat being any that covers it (§3.1, §4.4). The chain is looked up in the capacity of `to`
/// and its binding read as a capacity is, by `capacity::held`.
///
/// # Errors
///
/// [`Stop::Ask`] where the chain is not known; [`Stop::Fault`] for a chain that is another
/// principal's, or a binding found that is not the seat's or does not cover `to`.
fn bound<'r>(
    principal: &Principal,
    seat: &Seat,
    to: &Seat,
    round: &mut Round<'r>,
) -> Result<Option<&'r Live>, Stop> {
    let named = Capacity::Seat(to.clone());
    let key = (principal.clone(), seat.clone(), Some(named.clone()));
    let Some(chain) = round.need::<kind::Chain>(key)? else {
        return Ok(None);
    };
    let Some(attending) = acting::attending(principal, seat, Some(chain))? else {
        return Ok(None);
    };
    match capacity::held(&attending, Some(&named))? {
        Some(InCapacity::Held {
            named: _,
            binding: _,
            seat: _,
        }) => Ok(chain.binding.as_ref()),
        Some(InCapacity::Alone) | None => Ok(None),
    }
}

/// The places in the order that one step's entries take, one after another from the revision its
/// answers were read at (§1.1).
#[derive(Clone, Copy, Debug)]
pub struct Order(pub Bookmark);

impl Order {
    /// Returns the place the next entry takes, and moves past it.
    pub const fn next(&mut self) -> Bookmark {
        self.0 = next(self.0);
        self.0
    }
}

/// What a task's ending makes in its step (§1.5, §4.5): the task closed, what it serves, what it
/// moves of each budget it carries, and the plane's overruns that follow.
#[derive(Clone, Debug)]
pub struct Ends {
    /// The task, closed.
    pub task: Task,
    /// What it serves: an `ending` to its sender.
    pub served: Vec<Served>,
    /// What it moves of each budget.
    pub budgets: Vec<Carried>,
    /// The plane's entry for each overrun it records.
    pub overruns: Vec<Entry>,
    /// Each task above whose budget records an overrun, which that entry names, as it stands.
    pub carriers: Vec<Fact>,
}

/// Returns what ending `found` with `ending` at `now` makes, its overruns taking the places after
/// `order`'s (§1.5, §4.5): on each meter on which it carries a budget, `budget::ended` over the
/// chain from its own budget up through ended tasks.
///
/// # Errors
///
/// [`Stop::Ask`] where a budget of the chain is not known; [`Stop::Fault`] for a task that has
/// ended, or a budget it carries that the store does not keep.
pub fn ends(
    found: &Task,
    ending: Ending,
    now: Time,
    order: &mut Order,
    round: &mut Round<'_>,
) -> Result<Ends, Stop> {
    let closed = ending::closed(found.clone(), ending, now).map_err(Stop::Fault)?;
    closing(found, closed, now, &[], order, round)
}

/// Returns what ending `found` as `closed` makes in a step at `now`, as [`ends`] says, each budget
/// of a chain read as `moved` leaves it where an earlier end of the same step moved it.
///
/// # Errors
///
/// As [`ends`].
pub fn closing(
    found: &Task,
    closed: Task,
    now: Time,
    moved: &[Carried],
    order: &mut Order,
    round: &mut Round<'_>,
) -> Result<Ends, Stop> {
    let mut step = Moved::default();
    for meter in ending::budgeted(found) {
        let chain = chain(task::id(found), &meter, Reach::Ending, moved, round)?;
        let ended = budget::ended(chain);
        step.budgets.extend(ended.budgets);
        step.overruns.extend(ended.overruns);
    }
    let entries = overruns(&step.overruns, now, order);
    let above: Vec<Carried> = step
        .overruns
        .iter()
        .filter(|carried| carried.carrier != *task::id(found))
        .cloned()
        .collect();
    Ok(Ends {
        served: ending::served(&closed).into_iter().collect(),
        task: closed,
        budgets: step.budgets,
        overruns: entries,
        carriers: carriers(&above, round)?,
    })
}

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

/// Returns the plane's entry for a task's ending that its custodian's act made true, at the next
/// place after `order`'s (§4.5, §8.2): `end`, stating the ending's word.
#[must_use]
pub fn ended(found: &Id, ending: Ending, now: Time, order: &mut Order) -> Entry {
    reaction(
        Reaction::End,
        Declared {
            said: vec![Said::Name(Name(ending::word(ending).into()))],
            ..Declared::default()
        },
        order.next(),
        now,
        &[found],
    )
}
