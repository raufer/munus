// SPDX-License-Identifier: Apache-2.0
//! A step of time, and the stop of what names a fact past its due time.

use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Fact, Id, Measure, Name, Space, Time};
use kernel::shape::parties::{Capacity, Chain, Principal};
use kernel::shape::seats::{Hold, Seat};
use kernel::shape::task::{Closed, Ending, Task};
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
/// Scenario: the space of `sent`, then a step of time of 20 seconds, and a step of time whose
/// advance is no whole number (§5).
///
/// Expected behavior:
/// - the first is `ok`, appends no entry, and leaves the clock at 20 and the state as it was;
/// - the second is not built, in words that say why.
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
    assert_eq!(
        odd.ok().and_then(|odd| match odd {
            Built::NotBuilt(what) => Some(what),
            Built::Answered(_) => None,
        }),
        Some("time: an advance that is no whole number of seconds".to_owned())
    );
}

/// What names a task past its deadline, or a hold past its lease, stops as not built, and what
/// names neither is answered.
///
/// Scenario: the space of `sent`, read after 20 seconds, when nothing is due, and after 40,
/// when the task's deadline of 30 has passed and cy's lease of 50 has not; and after 60, when
/// cy's lease has passed too, dee's take of `desk/cy`, which cy's hold covers (§5; §8.1, step 4).
///
/// Expected behavior:
/// - after 20, the task reads as waiting, and bo's seat reads;
/// - after 40, the task's read and bo's seat's read, which counts it, stop as not built, in the
///   words of a task past its deadline, and cy's hold still reads;
/// - after 60, the read of cy's hold and dee's take each stop, in the words of a hold past its
///   lease or its term.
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
    assert_eq!(
        answered.ok().and_then(|sent| match sent {
            Built::NotBuilt(what) => Some(what),
            Built::Answered(_) => None,
        }),
        Some("act take: what fell due on a hold past its lease or its term".to_owned())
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
            custody: None,
        }),
    );
    known.put::<kind::Chain>(
        bound.clone(),
        Some(Chain {
            registration: ana,
            binding: Some(live),
            custody: None,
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
