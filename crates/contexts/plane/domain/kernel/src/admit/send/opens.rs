// SPDX-License-Identifier: Apache-2.0
//! What a send opens (§4.1, §4.2, §4.7): its shape checked against its address, its copies against
//! the seat's places and then its line; and, with nothing left to wait for, its entry, its message,
//! a task for each copy, and, under a line, the set its copies close as, which its receipt names.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::entry::{admitted, entry, refused};
use crate::ledger::budget;
use crate::saying::send::{self, Send, Sent};
use crate::saying::set::{self, Opening};
use crate::saying::{copies, stamp, task};
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Budget, Carried, Fact, Id, Name, Outcome, Time};
use crate::shape::machine::{Receipt, Referred};
use crate::shape::parties::Author;
use crate::shape::seats::Seat;
use crate::shape::task::Task;

/// The words of the kinds of fact whose ids the plane makes for a send: its message, each task it
/// opens, and the set its copies close as under a line.
pub const MESSAGE: &str = "message";
/// See [`MESSAGE`].
pub const TASK: &str = "task";
/// See [`MESSAGE`].
pub const SET: &str = "set";

/// Returns the refusal a send's shape gives, where it gives one (§4.7; §8.1): copies above the
/// places of its address's seat (`more_copies_than_places`); then its line, over a single copy
/// before its number (`line_over_one_copy`, `line_past_copies`, `line_below_one`).
///
/// # Errors
///
/// [`Stop::Ask`] where the address's role is not known; [`Stop::NotBuilt`] for a send of no
/// copies, for which the model opens nothing and fails; [`Stop::Fault`] for an address whose role is
/// not declared.
pub fn shaped(send: &Send, round: &mut Round<'_>) -> Result<Option<Verdict>, Stop> {
    if send.copies == 0 {
        return Err(Stop::NotBuilt(NotBuilt(
            "a send of no copies, which opens no task",
        )));
    }
    let Some(addressed) = round.need::<kind::Role>(send.to.role.clone())?.as_ref() else {
        return Err(Stop::Fault(Fault("an address whose role is not declared")));
    };
    if copies::more_than_places(send.copies, addressed.places) {
        return Ok(Some(refused("more_copies_than_places", None)));
    }
    Ok(send
        .set
        .and_then(|closing| set::refused(closing.line, send.copies))
        .map(|code| refused(code, None)))
}

/// What a send is made under, once its checks passed: the task its turn gave it as its parent,
/// the budget each of its tasks is given on each meter, and each budget above at its new numbers.
pub type Under<'a> = (Option<&'a Task>, Vec<Budget>, Vec<Carried>);

/// Returns the verdict of a send by `author` as `seat` with nothing left to wait for (§4.1, §4.2,
/// §4.7): its entry at the place after the revision read, naming its message, each copy in order
/// and, under a line, its set; the message; a task waiting at the address for each copy, all under
/// one parent and one stamp, each carrying the budget the send gives, the draw above being their
/// sum; each served to the address's head as a `task`; under a line, the set, open, with every
/// copy's deadline; and its receipt: the set, or one task, with the outcome recorded, or the copies
/// in order, which record none apart.
///
/// # Errors
///
/// [`Stop::Ask`] where the revision or an id is not known; [`Stop::Fault`] for a send of no copies,
/// a first copy that does not wait or has no deadline, and a send under a line by no principal.
pub fn opened(
    made: &Made,
    send: &Send,
    seat: &Seat,
    author: Author,
    (parent, given, drawn): Under<'_>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let at = *round.need::<kind::Revision>(())?;
    let message = round.need::<kind::Made>((Name(MESSAGE.into()), 1))?.clone();
    let ids = made_ids(send.copies, round)?;
    let set_id = match send.set {
        Some(_) => Some(round.need::<kind::Made>((Name(SET.into()), 1))?.clone()),
        None => None,
    };
    let Some((first, more)) = ids.split_first() else {
        return Err(Stop::Fault(Fault("a send of no copies")));
    };
    let mut carried = drawn;
    for id in &ids {
        carried.extend(
            given
                .iter()
                .map(|one| budget::given(id.clone(), one.clone())),
        );
    }
    let making = Sent {
        act: made.id.clone(),
        author: author.clone(),
        sender: seat.clone(),
        message: message.clone(),
        task: first.clone(),
        budgets: given,
        parent: parent.map(|parent| task::id(parent).clone()),
        stamp: stamp::stamped(parent),
        set: set_id.clone(),
    };
    let opened = send::opened(send, making, now);
    let copied = copies::copied(&opened.task, more).map_err(Stop::Fault)?;
    let mut effects = vec![&message];
    effects.extend(&ids);
    effects.extend(&set_id);
    let lined = match (send.set, &set_id) {
        (Some(closing), Some(id)) => {
            let deadline = task::deadline(task::envelope(&opened.task))
                .ok_or(Stop::Fault(Fault("a send's first copy with no deadline")))?;
            let opening = Opening {
                id: id.clone(),
                root: message.clone(),
                sender: seat.clone(),
                principal: sent_by(&author)?,
                copies: ids.clone(),
            };
            Some(set::opened(opening, closing, deadline))
        }
        (Some(_) | None, _) => None,
    };
    let mut facts = vec![Fact::Message(opened.message), Fact::Task(opened.task)];
    let mut heads = vec![opened.served];
    for (copy, served) in copied {
        facts.push(Fact::Task(copy));
        heads.push(served);
    }
    facts.extend(lined.map(Fact::Set));
    let mut verdict = admitted(
        entry(made, author, at, now, &effects),
        facts,
        heads,
        Some(receipt(first, &ids, set_id.as_ref())),
    );
    verdict.budgets = carried;
    Ok(verdict)
}

/// Returns a send's receipt (§4.7, §13): its set under a line, or its one task, with the outcome
/// recorded; or its copies in order, which record none apart.
fn receipt(first: &Id, ids: &[Id], set: Option<&Id>) -> Receipt {
    match (set, ids.len()) {
        (Some(set), _) => Receipt {
            refers: Referred::One(set.clone()),
            outcome: Some(Outcome::Admitted),
        },
        (None, 1) => Receipt {
            refers: Referred::One(first.clone()),
            outcome: Some(Outcome::Admitted),
        },
        (None, _) => Receipt {
            refers: Referred::Several(ids.to_vec()),
            outcome: None,
        },
    }
}

/// Returns the principal that made a send, to whom its set is owed.
///
/// # Errors
///
/// [`Stop::Fault`] for a send made by no principal.
fn sent_by(author: &Author) -> Result<crate::shape::parties::Principal, Stop> {
    match author {
        Author::Principal {
            principal,
            seat: _,
            capacity: _,
            chain: _,
        } => Ok(principal.clone()),
        Author::Owner(_) | Author::Plane(_) => {
            Err(Stop::Fault(Fault("a send under a line by no principal")))
        }
    }
}

/// Returns the ids the plane makes for a send's `copies` tasks, in order, each question named at
/// once where it is not known.
///
/// # Errors
///
/// [`Stop::Ask`] where an id is not known.
fn made_ids(copies: u32, round: &mut Round<'_>) -> Result<Vec<Id>, Stop> {
    let named: Vec<Option<Id>> = (1..=copies)
        .map(|n| round.read::<kind::Made>((Name(TASK.into()), n)).cloned())
        .collect();
    named
        .into_iter()
        .collect::<Option<Vec<Id>>>()
        .ok_or(Stop::Ask)
}
