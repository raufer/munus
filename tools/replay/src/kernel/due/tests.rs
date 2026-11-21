// SPDX-License-Identifier: Apache-2.0
//! A step of time, and the stop of what names a fact past its due time.

use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Fact, Id, Measure, Name, Space, Time};
use kernel::shape::parties::{Capacity, Chain, Principal};
use kernel::shape::seats::{Hold, Seat};
use kernel::shape::task::{
    By, Closed, Custodian, Custody, Ending, Gated, Milestones, Reason, Taken, Task, Waiting,
    Working,
};
use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::driver::{Built, Driver};
use crate::form::Query;
use crate::kernel::{Kernel, KernelDriver};

/// Returns a step of the kit, as a map.
fn step(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

/// Returns the space after `steps`, each taken by the kernel's driver, under no line of §6.7's
/// default guards that a send would meet.
fn after(steps: &[Value]) -> Kernel {
    let mut driver = KernelDriver;
    let lines = step(
        &json!({"rate": null, "burst": null, "limit for a pair": null, "hops": null,
                            "unattended": null, "gated": null, "share": null}),
    );
    let Ok(Built::Answered(mut space)) = driver.new(&lines) else {
        panic!("no space");
    };
    for one in steps {
        match driver.step(space, &step(one)) {
            Ok(Built::Answered((next, _))) => space = next,
            other => panic!("the step {one} gave {other:?}"),
        }
    }
    space
}

/// The steps of a space where ana and bo attend their agents' seats, ana sent bo `x` with a
/// deadline of 30, and cy registers `desk/cy` under a role whose lease is 50 seconds.
fn sent() -> Vec<Value> {
    vec![
        json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role",
               "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
        json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role",
               "name": "desk", "declaration": {"scope": "key", "eligible": "any", "lease": 50}}),
        json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
        json!({"do": "act", "act": "take", "by": "bo", "as": null, "seat": "agent/bo"}),
        json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/bo",
               "content": "x", "deadline": 30}),
        json!({"do": "act", "act": "take", "by": "cy", "as": null, "seat": "desk/cy"}),
    ]
}

/// Returns what the kernel's driver answers `query` over `space`, as a value or the words of
/// what is not built.
fn read(space: &Kernel, query: Value) -> Result<Value, String> {
    let Ok(query) = Query::try_from(query) else {
        panic!("no query");
    };
    match KernelDriver.read(space, &query) {
        Ok(Built::Answered(answer)) => Ok(answer),
        Ok(Built::NotBuilt(what)) => Err(what),
        Err(fault) => panic!("a fault: {}", fault.0),
    }
}

/// A step of time moves the clock and nothing else.
///
/// Scenario: the space of `sent`, then a step of time of 20 seconds and, after it, one of 15; and
/// a step of time whose advance is no whole number (§5).
///
/// Expected behavior:
/// - the first is `ok`, appends no entry, and leaves the clock at 20 and the state as it was;
/// - the second moves the clock on from there, to 35, and the state stays as it was;
/// - a step whose advance is no whole number is not built, in words that say why.
#[test]
fn a_step_of_time_moves_the_clock_and_nothing_else() {
    let before = after(&sent());
    let mut driver = KernelDriver;

    let moved = driver.step(before.clone(), &step(&json!({"do": "time", "advance": 20})));
    let odd = driver.step(
        before.clone(),
        &step(&json!({"do": "time", "advance": "soon"})),
    );

    let Ok(Built::Answered((space, observed))) = moved else {
        panic!("not taken: {moved:?}");
    };
    assert_eq!(
        (observed.outcome.as_str(), observed.entries.len()),
        ("ok", 0)
    );
    assert_eq!((space.now.0, &space.state), (20, &before.state));
    let again = driver.step(space, &step(&json!({"do": "time", "advance": 15})));
    let Ok(Built::Answered((later, _))) = again else {
        panic!("not taken: {again:?}");
    };
    assert_eq!((later.now.0, &later.state), (35, &before.state));
    assert_eq!(
        odd.ok().and_then(|odd| match odd {
            Built::NotBuilt(what) => Some(what),
            Built::Answered(_) => None,
        }),
        Some("time: an advance that is no whole number of seconds".to_owned())
    );
}

/// What names a task past its deadline, or a hold past its lease, stops as not built, what
/// names neither is answered, and a take applies what fell due on the holds of its place.
///
/// Scenario: the space of `sent`, read after 20 seconds, when nothing is due, and after 40,
/// when the task's deadline of 30 has passed and cy's lease of 50 has not; and after 60, when
/// cy's lease has passed too, dee's take of `desk/cy`, which cy's hold covers (§5; §8.1, step 4).
///
/// Expected behavior:
/// - after 20, the task reads as waiting, and bo's seat reads;
/// - after 40, the task's read and bo's seat's read, which counts it, stop as not built, in the
///   words of a task past its deadline, and cy's hold still reads;
/// - after 60, the read of cy's hold stops, in the words of a hold past its lease or its term;
/// - dee's take is admitted, after the end of cy's hold, applied as due at 50.
#[test]
fn what_names_a_fact_past_its_due_time_stops_and_what_names_none_is_answered() {
    let at = |seconds: u64| {
        let mut steps = sent();
        steps.push(json!({"do": "time", "advance": seconds}));
        after(&steps)
    };
    let task = || json!({"task": "task-1"});
    let task_words = "read task: what fell due on a task past its deadline".to_owned();
    let hold_words = "read hold: what fell due on a hold past its lease or its term".to_owned();

    let early = at(20);
    assert_eq!(
        read(&early, task())
            .ok()
            .map(|seen| seen["position"].clone()),
        Some(json!("waiting"))
    );
    assert!(read(&early, json!({"seat": "agent/bo"})).is_ok());

    let late = at(40);
    assert_eq!(read(&late, task()), Err(task_words));
    assert_eq!(
        read(&late, json!({"seat": "agent/bo"})),
        Err("read seat: what fell due on a task past its deadline".to_owned())
    );
    assert!(read(&late, json!({"hold": "hold-3"})).is_ok());

    let lapsed = at(60);
    assert_eq!(read(&lapsed, json!({"hold": "hold-3"})), Err(hold_words));
    let answered = KernelDriver.step(
        lapsed,
        &step(&json!({"do": "act", "act": "take", "by": "dee", "as": null, "seat": "desk/cy"})),
    );
    let Ok(Built::Answered((_, taken))) = answered else {
        panic!("not taken: {answered:?}");
    };
    let words = |field: &str| -> Vec<Value> {
        taken
            .entries
            .iter()
            .map(|entry| entry[field].clone())
            .collect()
    };
    assert_eq!(
        (taken.outcome.as_str(), words("act"), words("due")),
        (
            "admitted",
            vec![json!("end"), json!("take")],
            vec![json!(50), Value::Null]
        )
    );
}

/// A task that has ended names nothing due, past its deadline or not.
///
/// Scenario: the space of `sent` after 40 seconds, its task past its deadline of 30 as it
/// stands, and the same space with that task ended by its sender's cancel at 10 (§4.5, §5).
///
/// Expected behavior:
/// - the open task's read stops as not built;
/// - the ended task reads as closed.
#[test]
fn a_task_that_has_ended_names_nothing_due() {
    let mut steps = sent();
    steps.push(json!({"do": "time", "advance": 40}));
    let open = after(&steps);
    let mut ended = open.clone();
    let id = Id("task-1".to_owned());
    let Some(Fact::Task(Task::Waiting(waiting))) = open.state.facts.get(&id).cloned() else {
        panic!("no waiting task");
    };
    let closed = Task::Closed(Closed {
        id: waiting.id,
        envelope: waiting.envelope,
        message: waiting.message,
        to: waiting.to,
        ended: Time(10),
        ending: Ending::Canceled,
        history: waiting.history,
    });
    ended.state.facts.insert(id, Fact::Task(closed));

    assert!(read(&open, json!({"task": "task-1"})).is_err());
    assert_eq!(
        read(&ended, json!({"task": "task-1"}))
            .ok()
            .map(|seen| seen["position"].clone()),
        Some(json!("closed"))
    );
}

/// A task past its deadline is looked at in each open position, and in no way of closing.
///
/// Scenario: the space of `sent` after 40 seconds, its task past its deadline of 30, put by hand
/// in each open position: gated at a cap of its address, waiting at the plane, taken under
/// `hold-2` at `agent/bo`, and taken on there; and closed at 10 in each way: completed by
/// attention, an answer or a report, refused as declined, failed or gone, canceled, and expired.
/// Each is the answer to a read of the task, and the space's task under a count of open tasks
/// (§4.2, §4.5, §5).
///
/// Expected behavior:
/// - each open position is in the words of a task past its deadline, read and counted;
/// - each closed one names nothing due, read or counted.
#[test]
fn a_task_past_its_deadline_is_looked_at_in_each_open_position_and_no_closed_one() {
    let mut steps = sent();
    steps.push(json!({"do": "time", "advance": 40}));
    let space = after(&steps);
    let id = Id("task-1".to_owned());
    let Some(Fact::Task(Task::Waiting(waiting))) = space.state.facts.get(&id).cloned() else {
        panic!("no waiting task");
    };
    let (open, closed) = positions(&waiting);
    let count = (
        Measure {
            name: Name("unattended".to_owned()),
        },
        Vec::new(),
        Time(0),
    );
    let looked = |task: &Task| {
        let mut known = Answers::default();
        known.put::<kind::Task>(id.clone(), Some(task.clone()));
        known.put::<kind::Measure>(count.clone(), 0);
        let mut counted = space.clone();
        counted
            .state
            .facts
            .insert(id.clone(), Fact::Task(task.clone()));
        (
            super::past(&space, &Question::Task(id.clone()), &known),
            super::past(&counted, &Question::Measure(count.clone()), &known),
        )
    };

    for task in &open {
        assert_eq!(
            looked(task),
            (Some(super::TASK), Some(super::TASK)),
            "{task:?}"
        );
    }
    for task in &closed {
        assert_eq!(looked(task), (None, None), "{task:?}");
    }
}

/// Returns `waiting` in each open position, gated, waiting, taken under `hold-2` at the address
/// and taken on there at 5; and closed at 10 in each of the eight ways of closing.
fn positions(waiting: &Waiting) -> ([Task; 4], [Task; 8]) {
    let custody = Custody {
        custodian: Custodian::Seat {
            seat: waiting.to.clone(),
            principal: kernel::shape::parties::Principal(kernel::shape::ledger::Name(
                "bo".to_owned(),
            )),
        },
        source: Id("hold-2".to_owned()),
        milestones: Milestones::default(),
    };
    let open = [
        Task::Gated(Gated {
            id: waiting.id.clone(),
            envelope: waiting.envelope.clone(),
            message: waiting.message.clone(),
            to: waiting.to.clone(),
            history: waiting.history.clone(),
        }),
        Task::Waiting(waiting.clone()),
        Task::Taken(Taken {
            id: waiting.id.clone(),
            envelope: waiting.envelope.clone(),
            message: waiting.message.clone(),
            to: waiting.to.clone(),
            custody: custody.clone(),
            taken_on: None,
            history: waiting.history.clone(),
        }),
        Task::Working(Working {
            id: waiting.id.clone(),
            envelope: waiting.envelope.clone(),
            message: waiting.message.clone(),
            to: waiting.to.clone(),
            custody,
            taken_on: Time(5),
            history: waiting.history.clone(),
        }),
    ];
    let closed = [
        Ending::Completed(By::Attention),
        Ending::Completed(By::Answer),
        Ending::Completed(By::Report),
        Ending::Refused(Reason::Declined),
        Ending::Refused(Reason::Failed),
        Ending::Refused(Reason::Gone),
        Ending::Canceled,
        Ending::Expired,
    ]
    .map(|ending| {
        Task::Closed(Closed {
            id: waiting.id.clone(),
            envelope: waiting.envelope.clone(),
            message: waiting.message.clone(),
            to: waiting.to.clone(),
            ended: Time(10),
            ending,
            history: waiting.history.clone(),
        })
    });
    (open, closed)
}

/// The answers by hand of the test below, over `space`: cy's hold `hold-3` as the hold, the holds
/// that cover `desk/cy` and those it holds; a chain of it alone, and one of ana's registration
/// binding it; the task `task-1`; a count of open tasks; and the role `desk` as not declared.
type ByHand = (
    Answers,
    Seat,
    (Principal, Seat, Option<Capacity>),
    (Principal, Seat, Option<Capacity>),
    Id,
    (Measure, Vec<kernel::shape::ledger::Grouped>, Time),
);

/// Returns the answers by hand of the test below, over `space`.
fn answers(space: &Kernel) -> ByHand {
    let fact = |space: &Kernel, id: &str| space.state.facts.get(&Id(id.to_owned())).cloned();
    let Some(Fact::Hold(cy)) = fact(space, "hold-3") else {
        panic!("no hold of cy");
    };
    let Some(Fact::Hold(Hold::Live(ana))) = fact(space, "hold-1") else {
        panic!("no hold of ana");
    };
    let Hold::Live(live) = cy.clone() else {
        panic!("cy's hold has ended");
    };
    let desk = Seat {
        space: Space(Name("kit".to_owned())),
        role: Name("desk".to_owned()),
        point: Name("cy".to_owned()),
    };
    let principal = |who: &str| Principal(Name(who.to_owned()));
    let mut known = Answers::default();
    known.put::<kind::Hold>(Id("hold-3".to_owned()), Some(cy.clone()));
    known.put::<kind::Holders>(desk.clone(), vec![cy.clone()]);
    known.put::<kind::Held>(desk.clone(), vec![cy]);
    let alone = (principal("cy"), desk.clone(), None);
    let bound = (principal("ana"), desk.clone(), None::<Capacity>);
    known.put::<kind::Chain>(
        alone.clone(),
        Some(Chain {
            registration: live.clone(),
            binding: None,
        }),
    );
    known.put::<kind::Chain>(
        bound.clone(),
        Some(Chain {
            registration: ana,
            binding: Some(live),
        }),
    );
    let task = Id("task-1".to_owned());
    let Some(Fact::Task(found)) = fact(space, "task-1") else {
        panic!("no task");
    };
    known.put::<kind::Task>(task.clone(), Some(found));
    let count = (
        Measure {
            name: Name("unattended".to_owned()),
        },
        Vec::new(),
        Time(0),
    );
    known.put::<kind::Measure>(count.clone(), 0);
    known.put::<kind::Role>(Name("desk".to_owned()), None);
    (known, desk, alone, bound, task, count)
}

/// Each answer that names a hold or a task, and each count of open tasks, is looked at, and what
/// is due is due at its instant.
///
/// Scenario: the space of `sent`, one second before and at the instant when the task's deadline
/// of 30 comes, and when cy's lease of 50 runs out; each answer given by hand: the hold
/// `hold-3`; the holds that cover `desk/cy`, and those a seat holds, each `hold-3`; a chain
/// whose registration is `hold-3`, and one whose registration is ana's and whose binding is
/// `hold-3`; the task `task-1`; a count of open tasks; and a role (§5; §8.1, step 4).
///
/// Expected behavior:
/// - before each instant nothing is due;
/// - at 50 the hold, the holds of a seat, the holds it holds and either chain are in the words of
///   a hold past its lease or its term;
/// - at 30 the task and the count are in the words of a task past its deadline;
/// - a role names nothing due.
#[test]
fn each_answer_that_names_a_hold_or_a_task_is_looked_at_at_its_instant() {
    let at = |seconds: u64| {
        let mut steps = sent();
        steps.push(json!({"do": "time", "advance": seconds}));
        after(&steps)
    };
    let (known, desk, alone, bound, task, count) = answers(&at(50));
    let holds = [
        Question::Hold(Id("hold-3".to_owned())),
        Question::Holders(desk.clone()),
        Question::Held(desk),
        Question::Chain(alone),
        Question::Chain(bound),
    ];
    let tasks = [Question::Task(task), Question::Measure(count)];

    for question in &holds {
        assert_eq!(super::past(&at(49), question, &known), None, "{question:?}");
        assert_eq!(
            super::past(&at(50), question, &known),
            Some(super::HOLD),
            "{question:?}"
        );
    }
    for question in &tasks {
        assert_eq!(super::past(&at(29), question, &known), None, "{question:?}");
        assert_eq!(
            super::past(&at(30), question, &known),
            Some(super::TASK),
            "{question:?}"
        );
    }
    let role = Question::Role(Name("desk".to_owned()));
    assert_eq!(super::past(&at(60), &role, &known), None);
}

/// A hold whose last work is kept is past its due time only once its lease's silence has run out
/// after that work, and the driver answers the work kept under a hold as the state keeps it.
///
/// Scenario: the space of `sent`, cy's registration `hold-3` under a lease of 50, with work under
/// it kept at 20, asked at 69 and at 70; and the question of the work under `hold-3` and under a
/// hold with none kept (§3.2; §8.1, step 4).
///
/// Expected behavior:
/// - at 69 the hold names nothing due, and at 70 it is in the words of a hold past its lease or
///   its term;
/// - the work under `hold-3` is answered as 20, and under the other hold as none.
#[test]
fn a_hold_s_last_work_moves_when_it_is_past_its_due_time() {
    let hold = Id("hold-3".to_owned());
    let at = |seconds: u64| {
        let mut steps = sent();
        steps.push(json!({"do": "time", "advance": seconds}));
        let mut space = after(&steps);
        space.state.worked.insert(hold.clone(), Time(20));
        space
    };
    let (known, ..) = answers(&at(70));
    let named = Question::Hold(hold.clone());
    let mut asked = Answers::default();
    let other = Id("hold-9".to_owned());
    for id in [&hold, &other] {
        let question = Question::Worked(id.clone());
        crate::kernel::answer::answer(&at(0), &mut BTreeMap::new(), &question, &mut asked)
            .unwrap_or_else(|fault| panic!("{fault:?}"));
    }

    assert_eq!(super::past(&at(69), &named, &known), None);
    assert_eq!(super::past(&at(70), &named, &known), Some(super::HOLD));
    assert_eq!(asked.get::<kind::Worked>(&hold), Some(&Some(Time(20))));
    assert_eq!(asked.get::<kind::Worked>(&other), Some(&None));
}
