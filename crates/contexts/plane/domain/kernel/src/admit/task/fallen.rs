// SPDX-License-Identifier: Apache-2.0
//! What falls due on an act's way on the facts an act on a task names, recorded before it is
//! decided (§8.1, step 4): its author's registrations, then the task, its end at its deadline
//! after the ends of holds, as §8.2 orders them (§5), or, for a copy under a line, its set's.

use crate::admit::due::Fallen;
use crate::admit::task::{Order, closing, covered, ended, set};
use crate::parties::acting::Attending;
use crate::saying::joined::{self, Clock};
use crate::saying::task;
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, kind};
use crate::shape::ledger::{Bookmark, Fact, Id, Outcome, Time};
use crate::shape::task::{Ending, Task};
use crate::time::deadline;

/// Returns what fell due by `now` on every registration by which an act's author attends the seat
/// it acts as, the first of its chain among them, by `covered::brought` in the order of their
/// takes (§8.1, step 4), its entries taking the places after `at`.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a lease broken
/// by presence with a silence; [`Stop::Fault`] for a seat whose role is not declared.
pub fn chained(
    attending: &Attending<'_>,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Fallen, Stop> {
    if round
        .need::<kind::Role>(attending.seat().role.clone())?
        .is_none()
    {
        return Err(Stop::Fault(Fault(
            "a chain at a seat whose role is not declared",
        )));
    }
    covered::brought(
        &attending.registrations(),
        Fallen::default(),
        at,
        now,
        round,
    )
}

/// Returns the task `id` as what fell due on the act's way leaves it, or as the store answers it.
///
/// # Errors
///
/// [`Stop::Ask`] where the task is not known; [`Stop::NotBuilt`] for a task that does not exist.
pub fn named(id: &Id, fallen: &Fallen, round: &mut Round<'_>) -> Result<Task, Stop> {
    let Some(found) = round.need::<kind::Task>(id.clone())? else {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act on a task that does not exist",
        )));
    };
    Ok(fallen.task(id).unwrap_or(found).clone())
}

/// Returns `found` and what fell due, with its end at its deadline recorded where that has come
/// by `now` (§5; §8.1, step 4): the plane's `end`, `expired`, due at the deadline, at the place
/// after what fell due before it, and what the ending moves, serves and records after it; the task
/// closed at its deadline (§4.5). While a question stops the task's clock its deadline does not run
/// (§4.3). A copy under a line names its set, whose deadline is the copy's and does not stop for a
/// question: where it has come, the set closes `expired` first, and the copy as its close leaves it
/// (`set::lapsed`, §4.7).
///
/// # Errors
///
/// [`Stop::Ask`] where a budget the ending moves, or the set of a copy, is not known;
/// [`Stop::NotBuilt`] for a question whose time to reply has come, which tells the custodian and
/// runs the clock again, §5's own, and for a set's close on which anything waits; [`Stop::Fault`]
/// for a budget its task carries, or a set, that the store does not keep.
pub fn expire(
    found: Task,
    mut fallen: Fallen,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<(Task, Fallen), Stop> {
    let stopped = match joined::clock(&found, now) {
        Clock::Runs => false,
        Clock::Stopped => true,
        Clock::RanOut(_) => {
            return Err(Stop::NotBuilt(NotBuilt(
                "a question whose time to reply has come: `unanswered` served to the task's \
                 address, and its clock run again from that time (§5)",
            )));
        }
    };
    let Some(when) = deadline::come(&found, now).filter(|_| !stopped) else {
        return set::lapsed(found, fallen, at, now, round);
    };
    let mut order = Order(fallen.after(at));
    let mut end = ended(task::id(&found), Ending::Expired, now, &mut order);
    end.outcome = Outcome::Applied { due: when };
    let closed = deadline::expired(found.clone(), when).map_err(Stop::Fault)?;
    let ends = closing(&found, closed, now, &fallen.budgets, &mut order, round)?;
    fallen.due.push(end);
    fallen.due.extend(ends.follows);
    fallen.expired.push(Fact::Task(ends.task.clone()));
    fallen.expired.extend(ends.facts);
    fallen.served.extend(ends.served);
    fallen.budgets.extend(ends.budgets);
    Ok((ends.task, fallen))
}
