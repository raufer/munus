// SPDX-License-Identifier: Apache-2.0
//! A send about a fact (§4.3, §8.1): its checks before it is known whether it opens a task, and
//! the joined message, which opens none. What every act on a task shares finds the task it is
//! about and brings it up to date first (step 4); a lookup that missed, the address's role or the
//! fact, is refused; and `saying::joined` says, by the seat it is said as, whether it joins the
//! task. A message that does not join opens a task of its own, as a send to one seat does.
//!
//! A joined message opens no task, so it reads no turn and no parent, and meets neither the
//! repeats guard, nor the caps, nor the guard on hops; it counts against the rate, the burst and
//! the limit for a pair, which stop it as not built where they have a line, as they stop every
//! send. A budget on it is refused, since nothing carries one (§1.5). Its entry states `about`
//! and names the task alone, as the table of entry forms has it, though it makes the message too
//! (§1.1); it is made in no capacity, as it names none, and the take it lands first is made in
//! the capacity of the task's seat. Its receipt refers to its message.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::custody::{self, Lands};
use crate::admit::entry::{missed, refused, stating};
use crate::admit::nearest::nearest;
use crate::admit::task::{self, On, Order};
use crate::rules::gate;
use crate::rules::guards::{self, Guard};
use crate::saying::joined::{self, Side};
use crate::saying::on::Stands;
use crate::saying::send::{self, Saying, Send};
use crate::saying::task as read;
use crate::shape::act::Act;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Id, Name, Time};
use crate::shape::machine::Receipt;
use crate::shape::parties::{Author, Party, Principal};
use crate::shape::rules::Scope;
use crate::shape::seats::Seat;
use crate::shape::turn::{Item, Served};

/// The word of a message, the kind of fact whose id the plane makes for a joined message.
const MESSAGE: &str = "message";

/// Names the reads a send about a fact needs once its id is looked up: what every act on the task
/// it is about needs, the address's role, the rules that may match and the id of its message;
/// and, where no task has the fact's id, the other facts it may be.
pub fn reads(made: &Made, about: &Id, principal: &Principal, round: &mut Round<'_>) {
    task::reads(made, principal, about, round);
    if let Some(None) = round.read::<kind::Task>(about.clone()) {
        round.read::<kind::Message>(about.clone());
        round.read::<kind::Set>(about.clone());
        round.read::<kind::Hold>(about.clone());
        round.read::<kind::Gated>(about.clone());
    }
    round.read::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send));
    round.read::<kind::Made>((Name(MESSAGE.into()), 1));
}

/// Makes the checks of a send about the fact `about` that come before it is known whether it opens
/// a task, and returns the verdict where it joins a task or is refused here; none where it opens a
/// task of its own, as any send to one seat does (§4.3; §8.1): the seat it is made as, attended
/// (`not_holder`); what falls due on its chain and on the task, recorded first (step 4); the
/// address's role (`undeclared`); the fact (`no_such_fact`); then, where it joins, its own checks.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a send about a
/// fact in a capacity it names, about a fact that is no task, set or message, and about a task
/// whose end fell due on its way where it opens a task of its own, and for what a joined message
/// meets that is not built.
pub fn checks(
    made: &Made,
    send: &Send,
    about: &Id,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<Verdict>, Stop> {
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "a send about a fact, in a capacity it names",
        )));
    }
    if round.need::<kind::Task>(about.clone())?.is_none() {
        return other(made, send, about, principal, now, round);
    }
    let on = match task::on(made, principal, about, now, round)? {
        Ok(on) => on,
        Err(refusal) => return Ok(Some(refusal)),
    };
    if round.need::<kind::Role>(send.to.role.clone())?.is_none() {
        let roles = round.need::<kind::Roles>(())?;
        let refusal = missed("undeclared", nearest(&send.to.role, roles));
        return Ok(Some(on.fallen.carried(refusal)));
    }
    let Some(side) = joined::side(&on.task, on.seat, on.hold, &send.to) else {
        if on.fallen.task(about).is_some() {
            return Err(Stop::NotBuilt(NotBuilt(
                "a send about a task whose end fell due on its way, which opens a task of its own",
            )));
        }
        return Ok(None);
    };
    let rules = round.need::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send))?;
    for guard in guards::met(rules).map_err(Stop::NotBuilt)? {
        if let Some(why) = met(guard) {
            return Err(Stop::NotBuilt(why));
        }
    }
    if gate::waits(rules).map_err(Stop::NotBuilt)?.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "a joined message that a rule gates",
        )));
    }
    if !send.budget.is_empty() {
        return Ok(Some(
            on.fallen.carried(refused("budget_without_task", None)),
        ));
    }
    let fallen = on.fallen.clone();
    let verdict = match side {
        Side::Sender => by_sender(made, send, about, on, now, round)?,
        Side::Addressed => by_address(made, send, about, on, now, round)?,
    };
    Ok(Some(fallen.carried(verdict)))
}

/// Returns why a guard in force with a line stops a joined message as not built, or none where it
/// does not meet it: a joined message opens no task, so neither the guard on hops, nor the repeats
/// guard, nor the caps count or gate it; it counts against the rate, the burst and the limit for a
/// pair as any message does (§4.3, §6.7).
const fn met(guard: Guard) -> Option<NotBuilt> {
    match guard {
        Guard::Rate | Guard::Burst | Guard::Pair => guards::not_built(guard),
        Guard::Hops
        | Guard::Repeats
        | Guard::Unattended
        | Guard::Gated
        | Guard::Share
        | Guard::Selections
        | Guard::Showings
        | Guard::Releases
        | Guard::Turns
        | Guard::Unfetched
        | Guard::Wakes
        | Guard::Fold
        | Guard::WakesShare
        | Guard::SpendOnWakes => None,
    }
}

/// Returns the verdict of a send about `about` where no task has that id, or none where it opens a
/// task of its own (§4.3): the seat it is made as, attended, and what falls due on its chain,
/// recorded first, an author whose registration ended on the way refused `not_holder`; the
/// address's role (`undeclared`); a message or a set it is about opens a task of its own; a fact
/// of another kind stops as not built; and no fact at all is `no_such_fact`.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a fact that is no
/// task, set or message.
fn other(
    made: &Made,
    send: &Send,
    about: &Id,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<Verdict>, Stop> {
    let attending = match task::acting(made, principal, round)? {
        Ok(attending) => attending,
        Err(refusal) => return Ok(Some(refusal)),
    };
    let at = *round.need::<kind::Revision>(())?;
    let fallen = task::fallen::chained(&attending, at, now, round)?;
    if fallen.ended(&attending.registration().id) {
        return Ok(Some(fallen.carried(refused("not_holder", None))));
    }
    if round.need::<kind::Role>(send.to.role.clone())?.is_none() {
        let roles = round.need::<kind::Roles>(())?;
        let refusal = missed("undeclared", nearest(&send.to.role, roles));
        return Ok(Some(fallen.carried(refusal)));
    }
    if round.need::<kind::Message>(about.clone())?.is_some()
        || round.need::<kind::Set>(about.clone())?.is_some()
    {
        return Ok(None);
    }
    if round.need::<kind::Hold>(about.clone())?.is_some()
        || round.need::<kind::Gated>(about.clone())?.is_some()
    {
        return Err(Stop::NotBuilt(NotBuilt(
            "a message about a fact that is no task, set or message",
        )));
    }
    Ok(Some(fallen.carried(refused("no_such_fact", None))))
}

/// Returns the verdict of a joined message by the task's sender, to its address (§4.3): its entry,
/// its message, the task with the message joined to it and the pause of an open question ended,
/// and `joined` served to the address. A time to reply by on it stops no clock: only a custodian's
/// joined message is a question.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known.
fn by_sender(
    made: &Made,
    send: &Send,
    about: &Id,
    on: On<'_>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let mut order = Order(on.fallen.after(*round.need::<kind::Revision>(())?));
    let author = said_as(on.principal, on.seat);
    let entry = stating(
        made,
        author.clone(),
        about_it(),
        order.next(),
        now,
        &[about],
    );
    let to = read::to(&on.task).clone();
    let (id, message) = message(made, send, &author, (on.seat, &to), about, now, round)?;
    let found = joined::answered(joined::joined(on.task, id.clone()), now);
    Ok(admitted(entry, None, (message, found), to, id))
}

/// Returns the verdict of a joined message by a holder of the task's seat, to its sender (§4.3,
/// §4.4): the custodian's, or that of a holder whose act lands the take first, takes the task on,
/// is work under the hold of the task's seat (§3.2), and with a time to reply by is a question,
/// which stops the task's clock; another holder's message, while one holds the task, is no act on
/// it: it is the seat's word, joins the task and waits with it, and takes nothing on. A task that
/// waits at a cap is refused `gated`.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a take of a task
/// set aside; [`Stop::Fault`] for a taking on of a task that nobody holds.
fn by_address(
    made: &Made,
    send: &Send,
    about: &Id,
    on: On<'_>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let mut order = Order(on.fallen.after(*round.need::<kind::Revision>(())?));
    let author = said_as(on.principal, on.seat);
    let Some(Party::Seat(sender)) = read::sender(read::envelope(&on.task)).cloned() else {
        return Err(Stop::NotBuilt(NotBuilt(
            "a message about a task whose sender is no seat",
        )));
    };
    if on.stands == Stands::Neither {
        let entry = stating(
            made,
            author.clone(),
            about_it(),
            order.next(),
            now,
            &[about],
        );
        let (id, message) = message(made, send, &author, (on.seat, &sender), about, now, round)?;
        let found = joined::joined(on.task, id.clone());
        return Ok(admitted(entry, None, (message, found), sender, id));
    }
    let worked = on.worked.clone();
    let acting = match custody::acting(made, on, Lands::AnyHolder, now, &mut order)? {
        Ok(acting) => acting,
        Err(refusal) => return Ok(refusal),
    };
    let entry = stating(
        made,
        author.clone(),
        about_it(),
        order.next(),
        now,
        &[about],
    );
    let seat = acting.on.seat;
    let (id, message) = message(made, send, &author, (seat, &sender), about, now, round)?;
    let taken = custody::acted(acting.task, &acting.on, &entry);
    let mut found = crate::saying::custody::taken_on(taken, now).map_err(Stop::Fault)?;
    found = joined::joined(found, id.clone());
    if let Some(by) = send.reply_by {
        found = joined::asked(found, by, now);
    }
    let mut verdict = admitted(entry, acting.landed, (message, found), sender, id);
    verdict.worked = worked;
    Ok(verdict)
}

/// The author of a joined message: the principal at the seat it is made as, in no capacity, since
/// it names none (§1.1, §2).
fn said_as(principal: &Principal, seat: &Seat) -> Author {
    Author::Principal {
        principal: principal.clone(),
        seat: seat.clone(),
        capacity: None,
        chain: Vec::new(),
    }
}

/// What a joined message's entry states: `about` (§1.1).
fn about_it() -> crate::shape::envelope::Declared {
    custody::named(&Name("about".into()))
}

/// Returns the id the plane makes for a joined message and the message, said as the first seat of
/// `between` to the second, about the task `about`, in its thread (§4.1).
///
/// # Errors
///
/// [`Stop::Ask`] where the id is not known.
fn message(
    made: &Made,
    send: &Send,
    author: &Author,
    (from, to): (&Seat, &Seat),
    about: &Id,
    now: Time,
    round: &mut Round<'_>,
) -> Result<(Id, crate::shape::saying::Message), Stop> {
    let id = round.need::<kind::Made>((Name(MESSAGE.into()), 1))?.clone();
    let saying = Saying {
        act: &made.id,
        author,
        from,
        to,
        about: Some(about),
    };
    let message = send::message(&saying, id.clone(), None, send.content.clone(), now);
    Ok((id, message))
}

/// Returns the verdict of a joined message admitted: the take it landed first, where it landed
/// one, its entry, the message and the task it joined, `joined` served to the other party `to`,
/// and its receipt, its message with no outcome.
fn admitted(
    entry: crate::shape::ledger::Entry,
    landed: Option<crate::shape::ledger::Entry>,
    (message, found): (crate::shape::saying::Message, crate::shape::task::Task),
    to: Seat,
    id: Id,
) -> Verdict {
    custody::verdict(
        landed,
        entry,
        vec![Fact::Message(message), Fact::Task(found)],
        vec![Served {
            seat: to,
            word: Item::Joined,
            fact: id.clone(),
        }],
        Some(Receipt {
            refers: id,
            outcome: None,
        }),
    )
}
