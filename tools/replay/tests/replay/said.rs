// SPDX-License-Identifier: Apache-2.0
//! What a run says: a failed vector as a finding in the repository's form, the summary in the
//! kit's own replayer's words, and each vector's result as JSON.

use replay::kernel::KernelDriver;
use replay::report::{self, Vector};
use serde_json::json;

use crate::stand_in::StandIn;

/// Each of the tool's own vectors replayed through the stand-in, its path as the tree holds it.
fn run() -> Vec<Vector> {
    let mut driver = StandIn::default();
    crate::VECTORS
        .iter()
        .map(|(name, text)| {
            report::file(
                &mut driver,
                &format!("tests/replay/vectors/{name}.jsonl"),
                text,
            )
        })
        .collect()
}

/// A failed vector is one finding in the repository's form, and no other result is.
///
/// Scenario: the twelve vectors under `vectors/`, replayed through the stand-in driver: five
/// pass, four fail at a difference, `breaks-the-form` is not in the form, and two are out of
/// scope.
///
/// Expected behavior:
/// - the first finding is ``[replay] tests/replay/vectors/fails-at-a-step-s-answer.jsonl:3:
///   The vector `fails-at-a-step-s-answer` failed at step 2 outcome: expected "gated", got
///   "admitted". — fix: Replay it alone with `cargo run -q -p replay --
///   tests/replay/vectors/fails-at-a-step-s-answer.jsonl`, and mend what gave the
///   observation, never the vector, which is what the model observed.``;
/// - there are five findings, as many as the vectors that fail;
/// - one finding starts ``[replay] tests/replay/vectors/breaks-the-form.jsonl:3: The vector
///   `breaks-the-form` is not in the form, so it was not replayed. The line is not a
///   step:``.
#[test]
fn a_failed_vector_is_one_finding_in_the_repository_s_form_and_no_other_result_is() {
    let findings: Vec<String> = run().iter().filter_map(Vector::finding).collect();

    assert_eq!(
        findings.first().map(String::as_str),
        Some(
            "[replay] tests/replay/vectors/fails-at-a-step-s-answer.jsonl:3: The vector `fails-at-a-step-s-answer` failed at step 2 outcome: expected \"gated\", got \"admitted\". — fix: Replay it alone with `cargo run -q -p replay -- tests/replay/vectors/fails-at-a-step-s-answer.jsonl`, and mend what gave the observation, never the vector, which is what the model observed."
        )
    );
    assert_eq!(findings.len(), 5);
    assert!(findings.iter().any(|line| line.starts_with(
        "[replay] tests/replay/vectors/breaks-the-form.jsonl:3: The vector `breaks-the-form` is not in the form, so it was not replayed. The line is not a step:"
    )));
}

/// The summary counts each result apart, and each input or read not built.
///
/// Scenario: the twelve vectors under `vectors/`, replayed through the stand-in driver, two
/// of them out of scope: one at the input `courier`, and one at the read `read seat`.
///
/// Expected behavior:
/// - the summary is `12 vectors, 21 steps: 5 passed, 5 failed, 2 out of scope`, then `out of
///   scope: 1 vectors at the first input or read not built: courier` and `out of scope: 1
///   vectors at the first input or read not built: read seat`;
/// - the run has failed.
#[test]
fn the_summary_counts_each_result_apart_and_each_input_or_read_not_built() {
    let vectors = run();

    assert_eq!(
        report::summary(&vectors),
        [
            "12 vectors, 21 steps: 5 passed, 5 failed, 2 out of scope",
            "out of scope: 1 vectors at the first input or read not built: courier",
            "out of scope: 1 vectors at the first input or read not built: read seat",
        ]
    );
    assert!(report::failed(&vectors));
}

/// Against the kernel's driver, no vector passes and none fails, and the run does not fail
/// for what is not built.
///
/// Scenario: the eleven vectors in the form, all but `breaks-the-form`, replayed through the
/// kernel's driver, which answers every input and every read as not built.
///
/// Expected behavior:
/// - the summary is `11 vectors, 0 steps: 0 passed, 0 failed, 11 out of scope`, then `out of
///   scope: 11 vectors at the first input or read not built: act take`;
/// - the run has not failed.
#[test]
fn against_the_kernel_none_passes_none_fails_and_the_run_does_not_fail_for_what_is_not_built() {
    let mut driver = KernelDriver;
    let vectors: Vec<Vector> = crate::VECTORS
        .iter()
        .filter(|(name, _)| *name != "breaks-the-form")
        .map(|(name, text)| report::file(&mut driver, name, text))
        .collect();

    assert_eq!(
        report::summary(&vectors),
        [
            "11 vectors, 0 steps: 0 passed, 0 failed, 11 out of scope",
            "out of scope: 11 vectors at the first input or read not built: act take",
        ]
    );
    assert!(!report::failed(&vectors));
}

/// Each vector's result is given as JSON, with the kit's keys.
///
/// Scenario: the twelve vectors under `vectors/`, replayed through the stand-in driver, each
/// result given as JSON.
///
/// Expected behavior:
/// - `out-of-scope-at-an-input-not-built` gives its `vector` and its `path`, `result` `out of
///   scope`, `where` `step 2`, `not_built` `courier` and `passed` `false`, and no other key;
/// - `a-send-and-its-reads` gives its `vector` and its `path`, `result` `passed` and `passed`
///   `true`, and no other key;
/// - `a-name-used-before-it-is-bound` gives as its `why` `step 2: the name @task1 is used
///   before anything bound it`.
#[test]
fn each_vector_s_result_is_given_as_json_with_the_kit_s_keys() {
    let vectors = run();
    let by_name = |name: &str| {
        vectors
            .iter()
            .find(|vector| vector.name == name)
            .map(Vector::json)
    };

    assert_eq!(
        by_name("out-of-scope-at-an-input-not-built"),
        Some(
            json!({"vector": "out-of-scope-at-an-input-not-built", "path": "tests/replay/vectors/out-of-scope-at-an-input-not-built.jsonl", "result": "out of scope", "where": "step 2", "not_built": "courier", "passed": false})
        )
    );
    assert_eq!(
        by_name("a-send-and-its-reads"),
        Some(
            json!({"vector": "a-send-and-its-reads", "path": "tests/replay/vectors/a-send-and-its-reads.jsonl", "result": "passed", "passed": true})
        )
    );
    assert_eq!(
        by_name("a-name-used-before-it-is-bound").and_then(|value| value.get("why").cloned()),
        Some(json!(
            "step 2: the name @task1 is used before anything bound it"
        ))
    );
}
