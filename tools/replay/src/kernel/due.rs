// SPDX-License-Identifier: Apache-2.0
//! A step of time, and what the driver holds to after one: an act or a read that names a fact
//! past its due time stops as not built, in words that name it, until the kernel builds what
//! falls due for that kind of fact (§5, §8.1, step 4). So no vector passes or fails by a due
//! thing left out.
//!
//! The facts with a due time are a task with a deadline, open, and a hold whose role states a
//! lease or a term, live. A fact is past its due time when its time has come by the space's
//! clock: a task's deadline by `saying::task::deadline`, a hold's next end by
//! `seats::read::due`. The driver looks at each fact a decider is answered, and at the tasks a
//! count of open tasks counts; it decides nothing of what falls due.

use kernel::acts::{Releasing, Stated, Taking};
use kernel::saying::task;
use kernel::seats::{read, region};
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Fact, Signal, Time};
use kernel::shape::parties::Chain;
use kernel::shape::seats::Hold;
use kernel::shape::task::Task;
use serde_json::{Map, Value};

use crate::driver::{Built, Observation};
use crate::kernel::Kernel;

/// The words of a task past its deadline.
pub const TASK: &str = "what fell due on a task past its deadline";

/// The words of a hold past its lease or its term.
pub const HOLD: &str = "what fell due on a hold past its lease or its term";

/// Takes a step of time, `{"do": "time", "advance": n}`: the clock moves on by `n` seconds, and
/// nothing else; none for any other step.
#[must_use]
pub fn time(space: &Kernel, step: &Map<String, Value>) -> Option<Built<(Kernel, Observation)>> {
    if step.get("do").and_then(Value::as_str) != Some("time") {
        return None;
    }
    let Some(advance) = step.get("advance").and_then(Value::as_u64) else {
        return Some(Built::NotBuilt(
            "time: an advance that is no whole number of seconds".to_owned(),
        ));
    };
    let mut space = space.clone();
    space.now = Time(space.now.0.saturating_add(advance));
    Some(Built::Answered((
        space,
        Observation {
            outcome: "ok".to_owned(),
            refusal: None,
            receipt: None,
            entries: Vec::new(),
        },
    )))
}

/// What a decider applies itself of what falls due on the holds its answers name, so that the
/// driver does not stop it there (§8.1, step 4): an act on a hold, by the questions it names them
/// by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applies {
    /// Nothing: every hold and task past its due time stops it.
    Nothing,
    /// A take of a seat: the holds that cover its place and its author's chain.
    Take,
    /// A release or a revoke of a hold: the hold, and its author's chain.
    End,
    /// A send: its author's chain.
    Send,
}

impl Applies {
    /// Returns what the decider of `stated` applies itself.
    #[must_use]
    pub const fn of(stated: &Stated) -> Self {
        match stated {
            Stated::Take(Taking::Seat(_)) => Self::Take,
            Stated::Release(Releasing::Hold(_)) | Stated::Revoke(_) => Self::End,
            Stated::Send(_) => Self::Send,
            Stated::Rule(_)
            | Stated::Take(Taking::Task(_) | Taking::Amendment(_))
            | Stated::Release(Releasing::Task(_))
            | Stated::Report(_)
            | Stated::Answer(_)
            | Stated::Refuse(_)
            | Stated::Cancel(_)
            | Stated::Amend(_)
            | Stated::Attend(_)
            | Stated::Witness(_)
            | Stated::Assign(_) => Self::Nothing,
        }
    }

    /// Returns whether the decider applies itself what falls due on the holds `question` names.
    const fn covers(self, question: &Question) -> bool {
        matches!(
            (self, question),
            (Self::Take, Question::Chain(_) | Question::Overlapping(_))
                | (Self::End, Question::Chain(_) | Question::Hold(_))
                | (Self::Send, Question::Chain(_))
        )
    }
}

/// Returns the words of the first fact past its due time that the answer to `question` names,
/// or that a count of open tasks it asks counts, where the decider does not apply it itself;
/// none where there is none.
#[must_use]
pub fn unapplied(
    space: &Kernel,
    question: &Question,
    known: &Answers,
    applies: Applies,
) -> Option<&'static str> {
    if applies.covers(question) {
        return None;
    }
    past(space, question, known)
}

/// Returns the words of the first fact past its due time that the answer to `question` names,
/// or that a count of open tasks it asks counts; none where there is none.
#[must_use]
pub fn past(space: &Kernel, question: &Question, known: &Answers) -> Option<&'static str> {
    let holds: Vec<&Hold> = match question {
        Question::Hold(id) => known.get::<kind::Hold>(id)?.iter().collect(),
        Question::Holders(seat) => known.get::<kind::Holders>(seat)?.iter().collect(),
        Question::Held(seat) => known.get::<kind::Held>(seat)?.iter().collect(),
        Question::Chain(key) => {
            return known
                .get::<kind::Chain>(key)?
                .as_ref()
                .and_then(|chain| chained(space, chain));
        }
        Question::Task(id) => {
            return known
                .get::<kind::Task>(id)?
                .as_ref()
                .and_then(|found| overdue(space, found));
        }
        Question::Sourced(id) => {
            return known
                .get::<kind::Sourced>(id)?
                .iter()
                .find_map(|found| overdue(space, found));
        }
        Question::Measure(_) => return counted(space),
        Question::Principal(_)
        | Question::Entry(_)
        | Question::Owner(_)
        | Question::Epochs(_)
        | Question::Authorization(_)
        | Question::Begun(_)
        | Question::Overlapping(_)
        | Question::Roles(())
        | Question::Revoked(_)
        | Question::Offered(_)
        | Question::Members(_)
        | Question::Role(_)
        | Question::Grant(_)
        | Question::Rules(_)
        | Question::Sum(_)
        | Question::Message(_)
        | Question::Head(_)
        | Question::Copies(_)
        | Question::Set(_)
        | Question::Gated(_)
        | Question::Waiting(_)
        | Question::Budget(_)
        | Question::Meter(_)
        | Question::Turn(_)
        | Question::OpenTurn(_)
        | Question::Shown(_)
        | Question::Signal(_)
        | Question::Worked(_)
        | Question::Cursor(_)
        | Question::Due(_)
        | Question::Door(_)
        | Question::Hands(_)
        | Question::Live(_)
        | Question::Revision(())
        | Question::Made(_)
        | Question::Nearest(_)
        | Question::Condition(_)
        | Question::Digest(_)
        | Question::Draw(_) => return None,
    };
    holds.into_iter().find_map(|hold| lapsed(space, hold))
}

/// The words of the hold of a chain past its due time, its registration or its binding.
fn chained(space: &Kernel, chain: &Chain) -> Option<&'static str> {
    let registration = Hold::Live(chain.registration.clone());
    lapsed(space, &registration).or_else(|| {
        chain
            .binding
            .clone()
            .and_then(|binding| lapsed(space, &Hold::Live(binding)))
    })
}

/// The words of a live hold past its next end by the clock.
fn lapsed(space: &Kernel, hold: &Hold) -> Option<&'static str> {
    let Hold::Live(live) = hold else {
        return None;
    };
    let role = space.state.roles.get(region::of(&live.region).1)?;
    let beat = space
        .state
        .signals
        .get(&(Signal::Heartbeat, live.id.clone()))
        .map(|kept| kept.at);
    let work = space.state.worked.get(&live.id).copied();
    read::next(role, live, read::Broken { beat, work })
        .filter(|at| *at <= space.now)
        .map(|_| HOLD)
}

/// The words of an open task past its deadline.
fn overdue(space: &Kernel, found: &Task) -> Option<&'static str> {
    let open = match found {
        Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_) => true,
        Task::Closed(_) => false,
    };
    task::deadline(task::envelope(found))
        .filter(|at| open && *at <= space.now)
        .map(|_| TASK)
}

/// The words of a task past its deadline among those a count of open tasks counts: any open task
/// of the space, since the store's index counts by an address and a guard's group.
fn counted(space: &Kernel) -> Option<&'static str> {
    space.state.facts.values().find_map(|fact| match fact {
        Fact::Task(found) => overdue(space, found),
        Fact::Role(_) | Fact::Hold(_) | Fact::Message(_) => None,
    })
}

#[cfg(test)]
mod tests;
