// SPDX-License-Identifier: Apache-2.0
//! A step of time, and what is read and recorded after one.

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

/// A read reads each fact as it stands past its due time, and an act records first what fell
/// due on what it names.
///
/// Scenario: the space of `sent`, read after 40 seconds, when the task's deadline of 30 has
/// passed and cy's lease of 50 has not, and after 60, when cy's lease has passed too; then, after
/// 40, bo's take of the task, and after 60, dee's take of `desk/cy`, which cy's hold covers (§5;
/// §8.1, step 4, and "Whose before what": a refused act commits only what fell due on its author's
/// own facts; §8.3).
///
/// Expected behavior:
/// - after 40, the task reads as waiting and bo's seat counts it unattended;
/// - after 60, cy's hold reads as live;
/// - bo's take of the task is refused `closed`, and records nothing: the task's end is the plane's
///   own step;
/// - dee's take is admitted, after the end of cy's hold, due at 50.
#[test]
fn a_read_reads_each_fact_as_it_stands_and_an_act_records_what_fell_due_on_what_it_names() {
    let at = |seconds: u64| {
        let mut steps = sent();
        steps.push(json!({"do": "time", "advance": seconds}));
        after(&steps)
    };
    let late = at(40);
    let lapsed = at(60);
    let taken = |space: Kernel, act: Value| {
        let answered = KernelDriver.step(space, &step(&act));
        let Ok(Built::Answered((_, observed))) = answered else {
            panic!("not taken: {answered:?}");
        };
        let field = |name: &str| -> Vec<Value> {
            observed
                .entries
                .iter()
                .map(|entry| entry[name].clone())
                .collect()
        };
        (observed.outcome.clone(), field("act"), field("due"))
    };

    assert_eq!(
        read(&late, json!({"task": "task-1"}))
            .ok()
            .map(|seen| seen["position"].clone()),
        Some(json!("waiting"))
    );
    assert_eq!(
        read(&late, json!({"seat": "agent/bo"}))
            .ok()
            .map(|seen| seen["unattended"].clone()),
        Some(json!(1))
    );
    assert_eq!(
        read(&lapsed, json!({"hold": "hold-3"}))
            .ok()
            .map(|seen| seen["live"].clone()),
        Some(json!(true))
    );
    assert_eq!(
        taken(
            late,
            json!({"do": "act", "act": "take", "by": "bo", "as": "agent/bo", "task": "task-1"})
        ),
        ("refused".to_owned(), Vec::new(), Vec::new())
    );
    assert_eq!(
        taken(
            lapsed,
            json!({"do": "act", "act": "take", "by": "dee", "as": null, "seat": "desk/cy"})
        ),
        (
            "admitted".to_owned(),
            vec![json!("end"), json!("take")],
            vec![json!(50), Value::Null]
        )
    );
}

/// The courier's pass records what has fallen due by the space's time, through the kernel's
/// `React`, and folds it; a pass that states a field beyond `do` is not built.
///
/// Scenario: the space of `sent` after 60 seconds, when the task's deadline of 30 and cy's lease of
/// 50 have passed; the courier passes. And a pass stating `"at": 60` (§8.2).
///
/// Expected behavior:
/// - the pass is `ok`, and records the end of cy's hold, `lapsed` and due at 50, and then of the
///   task, `expired` and due at 30;
/// - after it, cy's hold reads as ended, and the task as closed;
/// - the pass stating a field is not built, in words that name it.
#[test]
fn the_courier_s_pass_records_what_fell_due_and_folds_it() {
    let mut steps = sent();
    steps.push(json!({"do": "time", "advance": 60}));
    let late = after(&steps);

    let passed = KernelDriver.step(late.clone(), &step(&json!({"do": "courier"})));
    let stated = KernelDriver.step(late, &step(&json!({"do": "courier", "at": 60})));

    let Ok(Built::Answered((space, observed))) = passed else {
        panic!("not taken: {passed:?}");
    };
    let field = |name: &str| -> Vec<Value> {
        (observed.entries.iter())
            .map(|entry| entry[name].clone())
            .collect()
    };
    assert_eq!(observed.outcome, "ok");
    assert_eq!(field("declared"), [json!(["lapsed"]), json!(["expired"])]);
    assert_eq!(field("due"), [json!(50), json!(30)]);
    let ended = |query: Value, field: &str| read(&space, query).map(|seen| seen[field].clone());
    assert_eq!(ended(json!({"hold": "hold-3"}), "live"), Ok(json!(false)));
    assert_eq!(
        ended(json!({"task": "task-1"}), "position"),
        Ok(json!("closed"))
    );
    assert!(matches!(stated, Ok(Built::NotBuilt(what)) if what == "courier: the field `at`"));
}
