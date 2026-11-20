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

#[test]
fn the_kernel_s_driver_passes_no_vector_and_puts_each_readable_one_out_of_scope_at_its_first_step()
{
    for (name, text) in crate::VECTORS {
        let Ok(read) = form::read(text) else {
            continue;
        };
        let first = read
            .steps
            .first()
            .map_or_else(String::new, |step| replay::kernel::words(&step.input));

        let result = vector(&mut KernelDriver, &read);

        assert_eq!(
            result,
            Replayed::OutOfScope {
                line: 2,
                at: "step 1".to_owned(),
                not_built: first
            },
            "{name}"
        );
    }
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
