// SPDX-License-Identifier: Apache-2.0
//! Each of the tool's own vectors, replayed: passed, failed at its first difference, or out of
//! scope at the first input or read not built; and the planted fault, caught at the step that
//! makes it.

use replay::driver::{Built, Driver};
use replay::form;
use replay::kernel::KernelDriver;
use replay::names::{Mismatch, Names};
use replay::replay::{Replayed, vector};
use serde_json::Value;

use crate::stand_in::StandIn;

/// Replays the tool's own vector `name` through `driver`.
fn replayed<D: Driver>(driver: &mut D, name: &str) -> Replayed {
    vector(driver, &form::read(crate::vector(name)).unwrap())
}

fn failed(line: usize, at: &str, why: &str) -> Replayed {
    Replayed::Failed {
        line,
        mismatch: Mismatch {
            at: at.to_owned(),
            why: why.to_owned(),
        },
    }
}

/// The vectors written to pass pass on the stand-in driver.
///
/// Scenario: four vectors, each replayed through a fresh stand-in: a seat taken and a send
/// with its reads; a send repeated and refused by the repeats guard; a task taken by the
/// name that its send bound; and a waiting task taken after the clock moves.
///
/// Expected behavior:
/// - each passes, after 2, 3, 4 and 5 steps in turn.
#[test]
fn the_vectors_written_to_pass_pass_on_the_stand_in() {
    for (name, steps) in [
        ("a-send-and-its-reads", 2),
        ("a-refusal-with-its-code-and-rule", 3),
        ("a-name-bound-in-one-step-and-used-in-a-later-one", 4),
        ("a-read-that-changes-two-steps-after-it-was-stated", 5),
    ] {
        assert_eq!(
            replayed(&mut StandIn::default(), name),
            Replayed::Passed { steps },
            "{name}"
        );
    }
}

/// A vector fails at its first difference, in a step's answer or in a read after a step.
///
/// Scenario: replayed through the stand-in driver, a vector that expects a send to be gated
/// where the stand-in admits it, and one that expects that send's task to be taken after the
/// clock moves, where nobody took it.
///
/// Expected behavior:
/// - the first fails at line 3, `step 2 outcome`: `expected "gated", got "admitted"`;
/// - the second fails at line 4, `step 3 read {"task": "@task1"}.position`: `expected
///   "taken", got "waiting"`.
#[test]
fn a_vector_fails_at_its_first_difference_in_a_step_s_answer_or_in_a_read_after_a_step() {
    assert_eq!(
        replayed(&mut StandIn::default(), "fails-at-a-step-s-answer"),
        failed(3, "step 2 outcome", "expected \"gated\", got \"admitted\"")
    );
    assert_eq!(
        replayed(&mut StandIn::default(), "fails-at-a-read-after-a-step"),
        failed(
            4,
            "step 3 read {\"task\": \"@task1\"}.position",
            "expected \"taken\", got \"waiting\""
        )
    );
}

/// A name used before anything bound it fails the step that uses it.
///
/// Scenario: a vector, replayed through the stand-in driver, whose second step takes the
/// task `@task1`, which no step bound.
///
/// Expected behavior:
/// - the vector fails at line 3, `step 2`: `the name @task1 is used before anything bound
///   it`.
#[test]
fn a_name_used_before_anything_bound_it_fails_the_step_that_uses_it() {
    assert_eq!(
        replayed(&mut StandIn::default(), "a-name-used-before-it-is-bound"),
        failed(
            3,
            "step 2",
            "the name @task1 is used before anything bound it"
        )
    );
}

/// An input or a read not built puts the vector out of scope, with what stopped it.
///
/// Scenario: replayed through the stand-in driver, a vector whose second step is a `courier`
/// step, which the stand-in has not built, and one whose first step reads a seat, a read the
/// stand-in has not built.
///
/// Expected behavior:
/// - the first is out of scope at line 3, `step 2`, where `courier` is not built;
/// - the second is out of scope at line 2, `step 1 read {"seat": "agent/ana"}`, where `read
///   seat` is not built.
#[test]
fn an_input_or_a_read_not_built_puts_the_vector_out_of_scope_with_what_stopped_it() {
    assert_eq!(
        replayed(
            &mut StandIn::default(),
            "out-of-scope-at-an-input-not-built"
        ),
        Replayed::OutOfScope {
            line: 3,
            at: "step 2".to_owned(),
            not_built: "courier".to_owned()
        }
    );
    assert_eq!(
        replayed(&mut StandIn::default(), "out-of-scope-at-a-read-not-built"),
        Replayed::OutOfScope {
            line: 2,
            at: "step 1 read {\"seat\": \"agent/ana\"}".to_owned(),
            not_built: "read seat".to_owned()
        }
    );
}

/// A difference that comes before what is not built still fails the vector.
///
/// Scenario: a vector, replayed through the stand-in driver, whose first step expects its
/// entry at revision 7, where the stand-in gives 1, and then reads a seat, a read the
/// stand-in has not built.
///
/// Expected behavior:
/// - the vector fails at line 2, `step 1 entries[0].revision`: `expected 7, got 1`.
#[test]
fn a_difference_that_comes_before_what_is_not_built_still_fails_the_vector() {
    assert_eq!(
        replayed(
            &mut StandIn::default(),
            "a-difference-before-a-read-not-built"
        ),
        failed(2, "step 1 entries[0].revision", "expected 7, got 1")
    );
}

/// The kernel's driver passes no vector, and puts each one that is in the form out of scope at
/// its first step.
///
/// Scenario: each of the tool's own twelve vectors, replayed through the kernel's driver;
/// each states in its head the setting `pair`, a name that the kit gives no line, which the
/// kernel's driver has not built, and one is not in the form.
///
/// Expected behavior:
/// - the one vector not read is `breaks-the-form`;
/// - each of the other eleven is out of scope at line 1, at `new`, where what is not built is
///   the setting `pair`, named in the words of the space's making.
#[test]
fn the_kernel_s_driver_passes_no_vector_and_puts_each_readable_one_out_of_scope_at_its_first_step()
{
    let mut unread = Vec::new();
    let mut results = Vec::new();

    for (name, text) in crate::VECTORS {
        match form::read(text) {
            Ok(read) => results.push((name, vector(&mut KernelDriver, &read))),
            Err(_) => unread.push(name),
        }
    }

    assert_eq!(unread, ["breaks-the-form"]);
    assert_eq!(results.len(), 11);
    for (name, result) in results {
        assert_eq!(
            result,
            Replayed::OutOfScope {
                line: 1,
                at: "new".to_owned(),
                not_built: "new: the setting `pair`".to_owned()
            },
            "{name}"
        );
    }
}

/// A read that is a step is not built in the words of its kind of read.
///
/// Scenario: a vector whose one step is a read of a measure that the model refused
/// `absence_unstated` (§13), replayed through the kernel's driver.
///
/// Expected behavior:
/// - the vector is out of scope at line 2, `step 1`, where `read measure` is not built.
#[test]
fn a_read_that_is_a_step_is_not_built_in_the_words_of_its_kind_of_read() {
    let text = "{\"vector\": \"v\"}\n{\"step\": 1, \"do\": \"read\", \"read\": {\"measure\": \"bug\", \"by\": \"owner\", \"absent\": \"own group\"}, \"expect\": {\"outcome\": \"refused\", \"refusal\": {\"code\": \"absence_unstated\"}, \"entries\": []}}\n";

    let result = vector(&mut KernelDriver, &form::read(text).unwrap());

    assert_eq!(
        result,
        Replayed::OutOfScope {
            line: 2,
            at: "step 1".to_owned(),
            not_built: "read measure".to_owned()
        }
    );
}

/// Takes each step of `name` through `driver` and compares its observation alone, as a replay
/// that compared answers and no read would: the step of the first difference, if any.
fn first_answer_that_differs<D: Driver>(driver: &mut D, name: &str) -> Option<u64> {
    let read = form::read(crate::vector(name)).unwrap();
    let Ok(Built::Answered(mut state)) = driver.new(&read.head.settings) else {
        return Some(0);
    };
    let mut names = Names::default();
    for step in &read.steps {
        let input = names
            .substitute(&Value::Object(step.input.clone()), "input")
            .unwrap();
        let Ok(Built::Answered((next, observed))) = driver.step(state, input.as_object().unwrap())
        else {
            return Some(step.number);
        };
        state = next;
        let wanted = |key: &str| step.expect.get(key).cloned().unwrap_or(Value::Null);
        let same = names
            .matches(
                &wanted("outcome"),
                &Value::String(observed.outcome),
                "outcome",
            )
            .is_ok()
            && (!step.expect.contains_key("refusal")
                || names
                    .matches(
                        &wanted("refusal"),
                        &observed.refusal.unwrap_or(Value::Null),
                        "refusal",
                    )
                    .is_ok())
            && (!step.expect.contains_key("receipt")
                || names
                    .matches(
                        &wanted("receipt"),
                        &observed.receipt.unwrap_or(Value::Null),
                        "receipt",
                    )
                    .is_ok())
            && names
                .matches(
                    &wanted("entries"),
                    &Value::Array(observed.entries),
                    "entries",
                )
                .is_ok();
        if !same {
            return Some(step.number);
        }
    }
    None
}

/// A fault in the state that no answer shows for three steps is caught at the step that
/// makes it.
///
/// Scenario: a vector of two seats taken, a send that makes a waiting task, three steps that
/// move the clock, then the task taken. A stand-in planted at step 4 makes the task's
/// custodian `cy` after that step, with no entry, so that no step's answer shows it until the
/// take at step 7 is refused.
///
/// Expected behavior:
/// - with no fault planted, the vector passes after 7 steps;
/// - with the fault planted, it fails at line 5, `step 4 read {"task": "@task1"}.position`:
///   `expected "waiting", got "taken"`;
/// - with the fault planted, a replay that compared the steps' answers alone, and no read,
///   would first differ at step 7;
/// - with no fault planted, such a replay finds no difference.
#[test]
fn a_fault_in_the_state_that_no_answer_shows_for_three_steps_is_caught_at_the_step_that_makes_it() {
    let name = "a-change-that-no-answer-shows-for-three-steps";
    let mut planted = StandIn { plant: Some(4) };

    let caught = replayed(&mut planted, name);

    assert_eq!(
        replayed(&mut StandIn::default(), name),
        Replayed::Passed { steps: 7 }
    );
    assert_eq!(
        caught,
        failed(
            5,
            "step 4 read {\"task\": \"@task1\"}.position",
            "expected \"waiting\", got \"taken\""
        )
    );
    assert_eq!(
        first_answer_that_differs(&mut StandIn { plant: Some(4) }, name),
        Some(7)
    );
    assert_eq!(
        first_answer_that_differs(&mut StandIn::default(), name),
        None
    );
}
