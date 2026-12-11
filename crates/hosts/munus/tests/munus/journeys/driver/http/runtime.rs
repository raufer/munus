// SPDX-License-Identifier: Apache-2.0
//! What a session's runtime keeps between its calls, so that it keeps its duty before it attends a
//! turn, as the wire's words at a pull's `tasks` say it: before it attends a turn in which a pull
//! went unanswered, or in which it took again a task a pull of the turn named, it pulls again in
//! that turn, naming each such task it still holds, a take whose answer was lost counting as held,
//! and no other; a task such a pull is refused `not_held` for is given up a task at a time, as that
//! reason's fix says. The duty is met once such a pull is answered, where nothing named is still
//! held, or once the turn has ended, as a pull refused `turn_ended` tells.
//!
//! A session that dies makes no more calls, so its runtime is dropped with it: a new start at the
//! agent's address, a `register` made again, begins with nothing kept.

use std::collections::{BTreeMap, BTreeSet};

use kit::{Agent, Answer, Driver as _, Shown, Task};

use super::calls::unanswered;
use super::{DUTY, Http};

/// The code that refuses a pull naming a task its runtime does not hold.
pub const NOT_HELD: &str = "not_held";

/// The code that refuses a pull into a turn that has ended.
pub const TURN_ENDED: &str = "turn_ended";

/// What one session's runtime keeps.
#[derive(Debug, Default)]
pub struct Runtime {
    /// By turn, the tasks it owes a pull before it attends, in the order first named.
    owed: BTreeMap<String, Vec<Task>>,
    /// By turn, every task its pulls named.
    named: BTreeMap<String, BTreeSet<Task>>,
    /// The tasks it learnt it no longer holds: a pull of each alone refused `not_held`, or its
    /// answer done.
    given_up: BTreeSet<Task>,
}

impl Runtime {
    /// Keeps what a pull of `tasks` into `turn` came to: an answer meets the turn's duty, as does a
    /// refusal that says the turn has ended; an unanswered pull owes one; a pull of one task alone
    /// refused `not_held` gives that task up.
    pub fn pulled(&mut self, turn: &str, tasks: &[Task], came: &Answer<Vec<Shown>>) {
        let named = self.named.entry(turn.to_owned()).or_default();
        named.extend(tasks.iter().cloned());
        match came {
            Answer::Done(_) => {
                self.owed.remove(turn);
            }
            Answer::Refused(refusal) if refusal.code == TURN_ENDED => {
                self.owed.remove(turn);
            }
            Answer::Refused(refusal) if refusal.code == NOT_HELD => {
                if let [task] = tasks {
                    self.given_up.insert(task.clone());
                }
            }
            Answer::Unsure => {
                let owed = self.owed.entry(turn.to_owned()).or_default();
                for task in tasks {
                    if !owed.contains(task) {
                        owed.push(task.clone());
                    }
                }
            }
            Answer::Refused(_) | Answer::Failed(_) | Answer::NotBuilt(_) => {}
        }
    }

    /// Keeps that the runtime took `task`, or may have, its answer lost: it holds it again, and owes
    /// a pull of it in each turn a pull of which named it.
    pub fn took(&mut self, task: &Task) {
        self.given_up.remove(task);
        for (turn, named) in &self.named {
            if named.contains(task) {
                let owed = self.owed.entry(turn.clone()).or_default();
                if !owed.contains(task) {
                    owed.push(task.clone());
                }
            }
        }
    }

    /// Keeps that the runtime answered `task`, which it then no longer holds.
    pub fn answered(&mut self, task: &Task) {
        self.given_up.insert(task.clone());
    }

    /// Returns the tasks the runtime owes a pull in `turn` before it attends it: each it still
    /// holds of those owed, in the order first named.
    pub fn owed(&self, turn: &str) -> Vec<Task> {
        self.owed.get(turn).map_or_default(|owed| {
            (owed.iter())
                .filter(|task| !self.given_up.contains(*task))
                .cloned()
                .collect()
        })
    }
}

impl Http {
    /// Pulls again in `agent`'s turn `turn` until the runtime's duty before an attend is met: a
    /// pull names what it still owes, or once one is refused `not_held`, the first of it alone, so
    /// that each task refused is given up; a pull answered, or refused `turn_ended`, meets it.
    ///
    /// # Errors
    ///
    /// What a pull came to that is none of those, as the attend's answer; or a failure, where
    /// [`DUTY`] pulls in a row went unanswered.
    pub(super) fn duty(&mut self, agent: &Agent, turn: &str) -> Result<(), Answer<()>> {
        let (mut alone, mut unanswered_in_a_row) = (false, 0);
        loop {
            let owed = self.runtime(agent).owed(turn);
            let named = match owed.as_slice() {
                [] => return Ok(()),
                [first, ..] if alone => vec![first.clone()],
                _ => owed,
            };
            match self.pull(agent, turn, &named) {
                Answer::Done(_) => return Ok(()),
                Answer::Refused(refusal) if refusal.code == TURN_ENDED => return Ok(()),
                Answer::Refused(refusal) if refusal.code == NOT_HELD => alone = true,
                Answer::Unsure if unanswered_in_a_row + 1 < DUTY => unanswered_in_a_row += 1,
                Answer::Unsure => {
                    return Err(Answer::Failed(format!(
                        "the runtime pulled {DUTY} times in a row before its attend, and no pull was answered"
                    )));
                }
                other @ (Answer::Refused(_) | Answer::Failed(_) | Answer::NotBuilt(_)) => {
                    return Err(unanswered(other));
                }
            }
        }
    }
}

/// Before it attends a turn whose pull went unanswered, the runtime pulls again in that turn,
/// naming what that pull named and nothing it keeps for later.
///
/// Scenario: through a running munus, `ana` tells `bo` two things, the first kept for later and
/// the second for now, and `bo`'s runtime takes both. A fault fails the commit of its pull of the
/// second into the turn `work`: the server never reads the call whole, keeps nothing of it, and no
/// answer comes. The runtime reports the cursor shown through the second, which passes the first
/// too, and attends `work`; `ana` reads her endings, and `bo` his seat.
///
/// Expected behavior:
/// - the pull is unsure, and the cursor is done;
/// - the attend is done, since the runtime pulled the second into `work` again before it, and that
///   pull opened the turn the attend ends;
/// - `ana` is served the second's ending, completed by attention, once, and no ending of the
///   first, which no pull of the turn named;
/// - one task waits at `bo`, the first.
#[test]
fn before_it_attends_a_turn_whose_pull_went_unanswered_the_runtime_pulls_again_naming_that_pull_s_tasks()
 {
    let mut driver = Http::default();
    let (ana, bo, later) = kit::journey::sent(&mut driver, "for later", 3_600).unwrap();
    let said = kit::Said {
        to: bo.clone(),
        text: "for now".to_owned(),
        within: 3_600,
        id: "ana-2".to_owned(),
    };
    let Answer::Done(kit::Sent { task: now }) = driver.send(&ana, &said) else {
        panic!("the second send was not done");
    };
    for task in [&later, &now] {
        assert_eq!(driver.take(&bo, task), Answer::Done(()));
    }

    assert_eq!(driver.arm(kit::Fault::FailTheNextCommit), Answer::Done(()));
    let pulled = driver.pull(&bo, "work", core::slice::from_ref(&now));
    let cursor = driver.cursor(&bo, &now);
    let attended = driver.attend(&bo, "work");

    assert_eq!(pulled, Answer::Unsure);
    assert_eq!(cursor, Answer::Done(()));
    assert_eq!(attended, Answer::Done(()));
    let attention = kit::Ending::Completed(kit::Completion::Attention);
    assert_eq!(driver.endings(&ana, &now), Answer::Done(vec![attention]));
    assert_eq!(driver.endings(&ana, &later), Answer::Done(Vec::new()));
    assert_eq!(driver.waiting(&bo), Answer::Done(1));
}

/// A call of a runtime's, in the turn `work`, for the table of what it owes.
enum Step {
    /// A pull of the tasks named, and what it came to.
    Pulled(&'static [&'static str], Answer<Vec<Shown>>),
    /// A take of the task named, done or unsure.
    Took(&'static str),
    /// An answer of the task named, done.
    Answered(&'static str),
}

/// What a runtime owes a pull before it attends a turn follows what its pulls, takes and answers in
/// that turn came to.
///
/// Scenario: a runtime that has kept nothing, and the turn `work`. Each case is a few of its calls
/// and what each came to: a pull of `t1` and `t2` unanswered, alone or made again and unanswered,
/// answered, refused `turn_ended`, refused `not_held` or failed; a pull of `t1` alone refused
/// `not_held` after the unanswered one; `t1` answered after it; `t1` taken again after a pull
/// named it, answered or refused; and a pull answered with no pull unanswered before it.
///
/// Expected behavior:
/// - an unanswered pull owes `t1` and `t2`, in that order, once, however often it is made;
/// - a pull answered, or refused `turn_ended`, after it owes nothing; one of both refused
///   `not_held`, or failed, owes both still;
/// - `t1` refused `not_held` alone, or answered, leaves `t2` alone owed;
/// - `t1` taken again after a pull of the turn named it is owed, whatever that pull came to;
/// - an answered pull with none unanswered owes nothing.
#[test]
fn what_a_runtime_owes_before_it_attends_follows_what_its_pulls_takes_and_answers_came_to() {
    let refused = |code: &str| {
        Answer::Refused(kit::Refusal {
            code: code.to_owned(),
            rule: None,
        })
    };
    let both: &[&str] = &["t1", "t2"];
    let first: &[&str] = &["t1"];
    let shown = || Answer::Done(Vec::new());
    let cases: Vec<(Vec<Step>, &[&str])> = vec![
        (vec![Step::Pulled(both, Answer::Unsure)], both),
        (
            vec![
                Step::Pulled(both, Answer::Unsure),
                Step::Pulled(both, Answer::Unsure),
            ],
            both,
        ),
        (
            vec![
                Step::Pulled(both, Answer::Unsure),
                Step::Pulled(both, shown()),
            ],
            &[],
        ),
        (
            vec![
                Step::Pulled(both, Answer::Unsure),
                Step::Pulled(both, refused(TURN_ENDED)),
            ],
            &[],
        ),
        (
            vec![
                Step::Pulled(both, Answer::Unsure),
                Step::Pulled(both, refused(NOT_HELD)),
            ],
            both,
        ),
        (
            vec![
                Step::Pulled(both, Answer::Unsure),
                Step::Pulled(both, Answer::Failed("a fault".to_owned())),
            ],
            both,
        ),
        (
            vec![
                Step::Pulled(both, Answer::Unsure),
                Step::Pulled(first, refused(NOT_HELD)),
            ],
            &["t2"],
        ),
        (
            vec![Step::Pulled(both, Answer::Unsure), Step::Answered("t1")],
            &["t2"],
        ),
        (vec![Step::Pulled(first, shown()), Step::Took("t1")], first),
        (
            vec![Step::Pulled(first, refused(NOT_HELD)), Step::Took("t1")],
            first,
        ),
        (vec![Step::Pulled(both, shown())], &[]),
    ];
    let task = |name: &str| Task(name.to_owned());
    for (number, (steps, due)) in cases.into_iter().enumerate() {
        let mut runtime = Runtime::default();

        for step in steps {
            match step {
                Step::Pulled(names, came) => {
                    let tasks: Vec<Task> = names.iter().map(|name| task(name)).collect();
                    runtime.pulled("work", &tasks, &came);
                }
                Step::Took(name) => runtime.took(&task(name)),
                Step::Answered(name) => runtime.answered(&task(name)),
            }
        }

        let due: Vec<Task> = due.iter().map(|name| task(name)).collect();
        assert_eq!(runtime.owed("work"), due, "case {number}");
    }
}

/// A pull the runtime owes that is refused `not_held` is made again a task at a time, giving up
/// each task refused, before the attend.
///
/// Scenario: through a running munus, `ana` sends `bo` a task open for a minute and one open for
/// an hour, and `bo`'s runtime takes both. A fault fails the commit of its pull of both into the
/// turn `work`, so nothing of it is kept and no answer comes. The held clock moves two minutes on,
/// and the first expires. The runtime reports the cursor shown through the second and attends
/// `work`; `ana` reads her endings.
///
/// Expected behavior:
/// - the pull is unsure;
/// - the attend is done: the pull made again of both is refused `not_held`, as the first has
///   ended, and made again a task at a time it gives the first up and fetches the second;
/// - `ana` is served the first's ending, expired, once, and the second's, completed by
///   attention, once.
#[test]
fn a_pull_the_runtime_owes_that_is_refused_not_held_is_made_again_a_task_at_a_time() {
    let mut driver = Http::default();
    let (ana, bo, brief) = kit::journey::sent(&mut driver, "for a minute", 60).unwrap();
    let said = kit::Said {
        to: bo.clone(),
        text: "for an hour".to_owned(),
        within: 3_600,
        id: "ana-2".to_owned(),
    };
    let Answer::Done(kit::Sent { task: long }) = driver.send(&ana, &said) else {
        panic!("the second send was not done");
    };
    let both = [brief.clone(), long.clone()];
    for task in &both {
        assert_eq!(driver.take(&bo, task), Answer::Done(()));
    }

    assert_eq!(driver.arm(kit::Fault::FailTheNextCommit), Answer::Done(()));
    let pulled = driver.pull(&bo, "work", &both);
    assert_eq!(driver.advance(120), Answer::Done(()));
    assert_eq!(driver.cursor(&bo, &long), Answer::Done(()));
    let attended = driver.attend(&bo, "work");

    assert_eq!(pulled, Answer::Unsure);
    assert_eq!(attended, Answer::Done(()));
    let expired = Answer::Done(vec![kit::Ending::Expired]);
    assert_eq!(driver.endings(&ana, &brief), expired);
    let attention = kit::Ending::Completed(kit::Completion::Attention);
    assert_eq!(driver.endings(&ana, &long), Answer::Done(vec![attention]));
}

/// A new start at an agent's address begins with a runtime that owes nothing: a session that dies
/// makes no more calls, so no pull it owed is made by the next.
///
/// Scenario: through a running munus, `ana` tells `bo` one thing, and `bo`'s first session takes
/// it; a fault fails the commit of its pull into the turn `work`, so nothing of it is kept and no
/// answer comes, and the session dies. A second session registers at `bo`'s address and attends a
/// turn of its own named `work`, which it never pulled into.
///
/// Expected behavior:
/// - the first session's pull is unsure;
/// - the second session's attend is refused `no_such_turn`: it made no pull first, so no turn of
///   that name is open;
/// - one task waits at `bo`.
#[test]
fn a_new_start_at_an_address_begins_with_a_runtime_that_owes_nothing() {
    let mut driver = Http::default();
    let (_, bo, task) = kit::journey::sent(&mut driver, "the build is green", 3_600).unwrap();
    assert_eq!(driver.take(&bo, &task), Answer::Done(()));

    assert_eq!(driver.arm(kit::Fault::FailTheNextCommit), Answer::Done(()));
    let pulled = driver.pull(&bo, "work", core::slice::from_ref(&task));
    assert_eq!(driver.register(&bo), Answer::Done(()));
    let attended = driver.attend(&bo, "work");

    assert_eq!(pulled, Answer::Unsure);
    let refusal = kit::Refusal {
        code: "no_such_turn".to_owned(),
        rule: None,
    };
    assert_eq!(attended, Answer::Refused(refusal));
    assert_eq!(driver.waiting(&bo), Answer::Done(1));
}
