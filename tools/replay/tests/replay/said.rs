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
/// Scenario: the tool's twelve own vectors, replayed through the stand-in driver: five pass,
/// four fail at a difference, one is not in the form, and two are out of scope.
///
/// Expected behavior:
/// - the findings are five, one for each vector that failed, in the order of the vectors,
///   each whole: `fails-at-a-step-s-answer` at line 3 and `fails-at-a-read-after-a-step` at
///   line 4, each with its first difference; `breaks-the-form` at line 3, not in the form
///   since its step is numbered `"two"`; `a-name-used-before-it-is-bound` at line 3; and
///   `a-difference-before-a-read-not-built` at line 2, though a read not built follows;
/// - a failure's fix replays the vector alone and mends what gave the observation, and a
///   refusal's fix records the vector again.
#[test]
fn a_failed_vector_is_one_finding_in_the_repository_s_form_and_no_other_result_is() {
    let findings: Vec<String> = run().iter().filter_map(Vector::finding).collect();
    let failed = |name: &str, line: u32, at: &str| {
        format!(
            "[replay] tests/replay/vectors/{name}.jsonl:{line}: The vector `{name}` failed at {at}. — fix: Replay it alone with `cargo run -q -p replay -- tests/replay/vectors/{name}.jsonl`, and mend what gave the observation, never the vector, which is what the model observed."
        )
    };

    assert_eq!(
        findings,
        [
            failed(
                "fails-at-a-step-s-answer",
                3,
                "step 2 outcome: expected \"gated\", got \"admitted\""
            ),
            failed(
                "fails-at-a-read-after-a-step",
                4,
                "step 3 read {\"task\": \"@task1\"}.position: expected \"taken\", got \"waiting\""
            ),
            "[replay] tests/replay/vectors/breaks-the-form.jsonl:3: The vector `breaks-the-form` is not in the form, so it was not replayed. The line is not a step: invalid type: string \"two\", expected u64. — fix: Record the vector again from the model, in the form that `tools/replay/schemas/line.v1.json` gives, rather than edit it by hand.".to_owned(),
            failed(
                "a-name-used-before-it-is-bound",
                3,
                "step 2: the name @task1 is used before anything bound it"
            ),
            failed(
                "a-difference-before-a-read-not-built",
                2,
                "step 1 entries[0].revision: expected 7, got 1"
            ),
        ]
    );
}

/// The summary counts each result apart, and each input or read not built.
///
/// Scenario: the tool's twelve own vectors, replayed through the stand-in driver, two of them
/// out of scope: one at the input `courier`, and one at the read `read seat`.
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
/// Scenario: the tool's eleven own vectors that are in the form, replayed through the
/// kernel's driver; each states in its head the setting `pair`, which the driver has not
/// built.
///
/// Expected behavior:
/// - the summary is `11 vectors, 0 steps: 0 passed, 0 failed, 11 out of scope`, then the one
///   line of the 11 out of scope at the space's making, under the setting `pair`;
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
            "out of scope: 11 vectors at the first input or read not built: new: the setting `pair`",
        ]
    );
    assert!(!report::failed(&vectors));
}

/// Each vector's result is given as JSON, with the kit's keys.
///
/// Scenario: the tool's twelve own vectors, replayed through the stand-in driver, each result
/// given as JSON.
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

/// A vector named otherwise by its head and by its file is refused at its first line under its
/// file's name, and one named alike passes.
///
/// Scenario: the text of the tool's own vector `a-send-and-its-reads`, replayed through the
/// stand-in driver twice: from a file named `a-send.jsonl`, and from a file of the name its
/// head gives.
///
/// Expected behavior:
/// - from `a-send.jsonl`, the vector is named `a-send`, and its one finding, whole, is at the
///   file's line 1: not in the form, with both names, and the fix that records it again;
/// - from a file of its own name, it passes.
#[test]
fn a_vector_named_otherwise_by_its_head_and_its_file_is_refused_and_one_named_alike_passes() {
    let text = crate::vector("a-send-and-its-reads");
    let mut driver = StandIn::default();

    let misnamed = report::file(&mut driver, "tests/replay/vectors/a-send.jsonl", text);
    let named = report::file(
        &mut driver,
        "tests/replay/vectors/a-send-and-its-reads.jsonl",
        text,
    );

    assert_eq!(misnamed.name, "a-send");
    assert_eq!(
        misnamed.finding().as_deref(),
        Some(
            "[replay] tests/replay/vectors/a-send.jsonl:1: The vector `a-send` is not in the form, so it was not replayed. Its head names it `a-send-and-its-reads`, and its file `a-send.jsonl`; a vector's head names it as its file does. — fix: Record the vector again from the model, in the form that `tools/replay/schemas/line.v1.json` gives, rather than edit it by hand."
        )
    );
    assert_eq!(named.word(), "passed");
}

/// A vector whose head's name and file's name differ only by an end that one of them adds is
/// refused, whichever adds it.
///
/// Scenario: the text of the tool's own vector `a-send-and-its-reads`, replayed through the
/// stand-in driver from two files: `a-send-and-its-reads-again.jsonl`, whose name begins with
/// the head's, and `a-send-and-its.jsonl`, whose name the head's begins with. What varies is
/// the file.
///
/// Expected behavior:
/// - from each file, the vector is named by its file, and its one finding, whole, is at the
///   file's line 1: not in the form, with both names, and the fix that records it again.
#[test]
fn a_vector_whose_head_and_file_differ_by_an_end_either_adds_is_refused() {
    let text = crate::vector("a-send-and-its-reads");
    let mut driver = StandIn::default();

    for stem in ["a-send-and-its-reads-again", "a-send-and-its"] {
        let path = format!("tests/replay/vectors/{stem}.jsonl");

        let vector = report::file(&mut driver, &path, text);

        assert_eq!(vector.name, stem);
        assert_eq!(
            vector.finding(),
            Some(format!(
                "[replay] {path}:1: The vector `{stem}` is not in the form, so it was not replayed. Its head names it `a-send-and-its-reads`, and its file `{stem}.jsonl`; a vector's head names it as its file does. — fix: Record the vector again from the model, in the form that `tools/replay/schemas/line.v1.json` gives, rather than edit it by hand."
            )),
            "{stem}"
        );
    }
}
