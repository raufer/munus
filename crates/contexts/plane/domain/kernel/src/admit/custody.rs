// SPDX-License-Identifier: Apache-2.0
//! The acts of a task's holder (§4.4, §4.5, §7, §8.1): a `take` of the task and of an amendment
//! offered, and a `report` on it; an `answer`, a `refuse` and a `release` are in `endings`, on the
//! same ground.
//! Each is made by its custodian, or, where
//! nobody holds the task, by a holder of its seat, whose act lands the take first in the same step
//! (§8.4, rule 3); any other is refused `not_custodian`, and an act on a task that waits at a cap
//! `gated`.

use alloc::{vec, vec::Vec};

use crate::acts::Made;
use crate::admit::entry::{refused, stating};
use crate::admit::task::{self, On, Order};
use crate::saying::amend;
use crate::saying::custody;
use crate::saying::on::{self, Report, Stands};
use crate::saying::task as read;
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Entry, Fact, Id, Name, Outcome, Time};
use crate::shape::machine::Receipt;
use crate::shape::parties::Principal;
use crate::shape::task::{Acted, By, Ending, Task};
use crate::shape::turn::Served;

pub mod endings;

/// Names every read an act of a task's holder needs once its id is looked up: what every act on a
/// task needs.
pub fn reads(made: &Made, principal: &Principal, id: &Id, round: &mut Round<'_>) {
    task::reads(made, principal, id, round);
}

/// Returns what an act on the task `id` finds, and the order its entries take from the revision
/// its answers were read at, or its refusal.
///
/// # Errors
///
/// As `task::on`, and [`Stop::Ask`] where the revision is not known.
pub fn found<'a, 'r: 'a>(
    made: &'a Made,
    principal: &'a Principal,
    id: &Id,
    now: Time,
    round: &mut Round<'r>,
) -> Result<Result<(On<'a>, Order), Verdict>, Stop> {
    let on = match task::on(made, principal, id, now, round)? {
        Ok(on) => on,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let order = Order(on.fallen.after(*round.need::<kind::Revision>(())?));
    Ok(Ok((on, order)))
}

/// Makes the act `act` of a task's holder on the task `id`, once what every act on a task shares
/// has found it, with the order its entries take after what fell due on its way; or returns the
/// refusal those checks give. Its verdict, admitted or refused, carries first what fell due (§1.1;
/// §8.1, step 4).
///
/// # Errors
///
/// As `task::on`, and whatever `act` stops for.
pub fn holding<'a, 'r: 'a>(
    made: &'a Made,
    principal: &'a Principal,
    id: &Id,
    now: Time,
    round: &mut Round<'r>,
    act: impl FnOnce(On<'a>, Order, &mut Round<'r>) -> Result<Verdict, Stop>,
) -> Result<Verdict, Stop> {
    match found(made, principal, id, now, round)? {
        Ok((on, order)) => {
            let fallen = on.fallen.clone();
            Ok(fallen.carried(act(on, order, round)?))
        }
        Err(refusal) => Ok(refusal),
    }
}

/// What an act of a task's holder comes to on a task that has ended (§4.5, §8.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    /// It is recorded as late, and counts for nothing.
    Late,
    /// It is refused `not_custodian`.
    Refused,
}

/// Returns the standing of an act of a holder on an open task, as [`acting`] gives it; or, on a
/// task that has ended, its verdict as `after` says: late, or refused `not_custodian`.
///
/// # Errors
///
/// As [`acting`].
pub fn unless_ended<'a>(
    made: &Made,
    on: On<'a>,
    after: After,
    now: Time,
    order: &mut Order,
) -> Result<Result<Acting<'a>, Verdict>, Stop> {
    if read::open(&on.task) {
        return acting(made, on, Lands::AnyHolder, now, order);
    }
    Ok(Err(match after {
        After::Late => late(made, &on, order, now),
        After::Refused => refused("not_custodian", None),
    }))
}

/// Who may land the take an act on a task makes first (§4.5, §8.4, rule 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lands {
    /// A holder of its seat, wherever it is.
    AnyHolder,
    /// A runtime at an agent's seat alone: at a seat that parties hold, only a holder that has
    /// taken the task may refuse it.
    AtAnAgentsSeat,
}

/// What an act of a holder has found once it may act: the act on the task, the take it lands
/// first, where it lands one, and the task as that take leaves it.
pub struct Acting<'a> {
    /// The act on the task.
    pub on: On<'a>,
    /// The take it lands first, where it lands one.
    pub landed: Option<Entry>,
    /// The task as that take leaves it.
    pub task: Task,
}

/// The words of an act admitted under a binding whose lease work breaks.
const WORK: &str = "work under a hold whose lease work breaks";

/// Holds that the act of `on`, which would be admitted under the hold of the task's seat its author
/// holds, is no work under a binding whose lease work breaks: such work starts the lease's silence
/// again (§3.2), and the kernel keeps no time of it yet.
///
/// # Errors
///
/// [`Stop::NotBuilt`] for work under such a binding.
fn unworked(on: &On<'_>) -> Result<(), Stop> {
    if on.work {
        return Err(Stop::NotBuilt(NotBuilt(WORK)));
    }
    Ok(())
}

/// Returns the act's standing once it may act on an open task (§4.4, §4.5, §8.4, rule 3): a
/// task that waits at a cap is refused `gated`; its custodian acts on it as it is; a holder of its
/// seat, where nobody holds it, lands the take first, at the next place after `order`'s; anyone
/// else is refused `not_custodian`. `lands` says who may land the take. Where it may act, the act
/// is work under the hold of the task's seat, which stops as not built where that is a binding
/// whose lease work breaks.
///
/// # Errors
///
/// As [`take`], and [`Stop::NotBuilt`] for work under a binding whose lease work breaks.
pub fn acting<'a>(
    made: &Made,
    on: On<'a>,
    lands: Lands,
    now: Time,
    order: &mut Order,
) -> Result<Result<Acting<'a>, Verdict>, Stop> {
    if read::position(&on.task) == read::Position::Gated {
        return Ok(Err(refused("gated", None)));
    }
    match on.stands {
        Stands::Custodian => {
            unworked(&on)?;
            Ok(Ok(Acting {
                task: on.task.clone(),
                landed: None,
                on,
            }))
        }
        Stands::Neither => Ok(Err(refused("not_custodian", None))),
        Stands::Lands if lands == Lands::AtAnAgentsSeat && read::to(&on.task) != on.seat => {
            Ok(Err(refused("not_custodian", None)))
        }
        Stands::Lands => {
            let (task, landed) = take(made, &on, now, order)?;
            Ok(Ok(Acting {
                on,
                landed: Some(landed),
                task,
            }))
        }
    }
}

/// Returns the task a take by the author of `on` leaves, and the take's entry at the next place
/// after `order`'s, stating its taker (§4.4).
///
/// # Errors
///
/// [`Stop::NotBuilt`] for a take of a task set aside, and for one under a binding whose lease work
/// breaks; [`Stop::Fault`] for a task the plane does not have, or a take with no hold of the
/// task's seat.
pub fn take(made: &Made, on: &On<'_>, now: Time, order: &mut Order) -> Result<(Task, Entry), Stop> {
    if read::position(&on.task) == read::Position::SetAside {
        return Err(Stop::NotBuilt(NotBuilt("a take of a task set aside")));
    }
    unworked(on)?;
    let Some(hold) = on.hold else {
        return Err(Stop::Fault(Fault("a take with no hold of the task's seat")));
    };
    let (custody, landing) = on::custody(on.principal, on.seat, read::to(&on.task), hold, now);
    let task = custody::took(on.task.clone(), custody, landing, now).map_err(Stop::Fault)?;
    let id = read::id(&on.task);
    let mut entry = stating(
        made,
        on.author.clone(),
        named(&on.principal.0),
        order.next(),
        now,
        &[id],
    );
    entry.act = crate::shape::act::Act::Take;
    Ok((task, entry))
}

/// Returns what states one name alone.
pub fn named(name: &Name) -> Declared {
    Declared {
        said: vec![Said::Name(name.clone())],
        ..Declared::default()
    }
}

/// Returns `task` with the act at `entry` recorded as its custodian's, under the registration of
/// `on` (§4.5): what says whether a turn that fetched it finished.
pub fn acted(mut found: Task, on: &On<'_>, entry: &Entry) -> Task {
    let (_, history) = read::parts_mut(&mut found);
    history.acts.push(Acted {
        registration: on.registration.id.clone(),
        incarnation: on.registration.generation,
        revision: entry.revision,
        time: entry.time,
    });
    found
}

/// The receipt of an act on the task `id`, `found`: the task, with the outcome recorded with the
/// send that opened it, `gated` where it opened at a gated act's pass (§5; §8.1, step 2).
pub fn receipt(id: &Id, found: &Task) -> Receipt {
    Receipt {
        refers: id.clone(),
        outcome: Some(match read::history(found).gated {
            Some(_) => Outcome::Gated,
            None => Outcome::Admitted,
        }),
    }
}

/// The verdict of an act on a task that lands `landed` first, records `entry`, makes `facts`,
/// serves `heads` and answers `receipt`.
pub fn verdict(
    landed: Option<Entry>,
    entry: Entry,
    facts: Vec<Fact>,
    heads: Vec<Served>,
    receipt: Option<Receipt>,
) -> Verdict {
    let mut verdict = crate::admit::entry::admitted(entry, facts, heads, receipt);
    verdict.landed = landed;
    verdict
}

/// Makes a `take` of a task and returns its verdict (§4.4, §8.1): the checks of an act on a task;
/// a task that has ended is refused `closed`, and one that waits at a cap `gated`; one its author
/// does not hold the seat of `not_holder`, and one another holds `taken`. At an agent's seat the
/// take moves custody and lays no duty; at a seat that parties hold it takes the task on.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for what an act on
/// a task meets that is not built, a take of a task its taker holds already, and one set aside.
pub fn task(
    made: &Made,
    id: &Id,
    on: &On<'_>,
    mut order: Order,
    now: Time,
) -> Result<Verdict, Stop> {
    match read::position(&on.task) {
        read::Position::Closed => return Ok(refused("closed", None)),
        read::Position::Gated => return Ok(refused("gated", None)),
        read::Position::Waiting
        | read::Position::Taken
        | read::Position::Working
        | read::Position::InputRequired
        | read::Position::SetAside => {}
    }
    match on.stands {
        Stands::Custodian => {
            return Err(Stop::NotBuilt(NotBuilt(
                "a take of a task its taker holds already, a repeated hand",
            )));
        }
        Stands::Neither if on.hold.is_none() => return Ok(refused("not_holder", None)),
        Stands::Neither => return Ok(refused("taken", None)),
        Stands::Lands => {}
    }
    let (taken, entry) = take(made, on, now, &mut order)?;
    Ok(verdict(
        None,
        entry,
        vec![Fact::Task(taken)],
        Vec::new(),
        Some(receipt(id, &on.task)),
    ))
}

/// Makes a `take` of the amendment offered of a task and returns its verdict (§7): only its
/// custodian takes it, and the offered deadline then holds under a new generation; anything else
/// is refused `no_offer`.
///
/// # Errors
///
/// [`Stop::NotBuilt`] for a take under a binding whose lease work breaks.
pub fn amendment(
    made: &Made,
    id: &Id,
    on: &On<'_>,
    mut order: Order,
    now: Time,
) -> Result<Verdict, Stop> {
    let taken = match on.stands {
        Stands::Custodian => amend::take_offer(on.task.clone()),
        Stands::Lands | Stands::Neither => None,
    };
    let Some(taken) = taken else {
        return Ok(refused("no_offer", None));
    };
    unworked(on)?;
    let entry = stating(
        made,
        on.author.clone(),
        named(&Name("amend".into())),
        order.next(),
        now,
        &[id],
    );
    Ok(verdict(
        None,
        entry,
        vec![Fact::Task(taken)],
        Vec::new(),
        Some(receipt(id, &on.task)),
    ))
}

/// Makes a `report` on a task and returns its verdict (§4.4, §4.5): a report on work takes the
/// task on; a completion report completes it, by `report`, and the plane's `end` follows; a
/// completion of a task that has ended, by a party that held it, is recorded as late and counts
/// for nothing.
///
/// # Errors
///
/// As [`task`].
pub fn report(
    made: &Made,
    report: &Report,
    on: On<'_>,
    mut order: Order,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let after = if report.completion && on::ever_held(&on.task, on.principal) {
        After::Late
    } else {
        After::Refused
    };
    let acting = match unless_ended(made, on, after, now, &mut order)? {
        Ok(acting) => acting,
        Err(done) => return Ok(done),
    };
    let said = if report.completion {
        named(&Name("report".into()))
    } else {
        Declared::default()
    };
    let entry = stating(
        made,
        acting.on.author.clone(),
        said,
        order.next(),
        now,
        &[&report.task],
    );
    let worked = acted(acting.task, &acting.on, &entry);
    if !report.completion {
        let worked = custody::taken_on(worked, now).map_err(Stop::Fault)?;
        return Ok(verdict(
            acting.landed,
            entry,
            vec![Fact::Task(worked)],
            Vec::new(),
            None,
        ));
    }
    completed(
        acting.landed,
        entry,
        &worked,
        By::Report,
        Vec::new(),
        now,
        &mut order,
        round,
    )
}

/// The verdict of a completion or an answer after the task ended, by a party that held it: its
/// entry states `late`, and changes nothing (§4.5).
pub fn late(made: &Made, on: &On<'_>, order: &mut Order, now: Time) -> Verdict {
    let entry = stating(
        made,
        on.author.clone(),
        named(&Name("late".into())),
        order.next(),
        now,
        &[read::id(&on.task)],
    );
    verdict(
        None,
        entry,
        vec![Fact::Task(on.task.clone())],
        Vec::new(),
        None,
    )
}

/// The verdict of an act that completes `worked` `by` its custodian: the act's entry, the plane's
/// `end` right after it, the `ending` served to the sender after `heads`, and what the ending
/// moves of each budget, with its overruns (§1.5, §4.5).
#[expect(
    clippy::too_many_arguments,
    reason = "the parts of one step, each the caller's: what it landed, its entry, the task, how it completed, what it served, the time, the order and the round"
)]
pub fn completed(
    landed: Option<Entry>,
    entry: Entry,
    worked: &Task,
    by: By,
    mut heads: Vec<Served>,
    now: Time,
    order: &mut Order,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let ending = Ending::Completed(by);
    let end = task::ended(read::id(worked), ending, now, order);
    let ends = task::ends(worked, ending, now, order, round)?;
    heads.extend(ends.served);
    let mut done = verdict(landed, entry, Vec::new(), heads, None);
    done.facts.push(Fact::Task(ends.task));
    done.follows.push(end);
    done.follows.extend(ends.overruns);
    done.facts.extend(ends.carriers);
    done.budgets = ends.budgets;
    Ok(done)
}
