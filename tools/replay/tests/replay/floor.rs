// SPDX-License-Identifier: Apache-2.0
//! The floor under the replay: a run held to the file of the vectors that pass, and that file
//! written, over the tool's own vectors replayed through the stand-in driver.

use replay::floor::{self, HEADER};
use replay::report::{self, Vector};

use crate::stand_in::StandIn;

/// Each of the tool's own vectors replayed through the stand-in, under its name alone.
fn run() -> Vec<Vector> {
    let mut driver = StandIn::default();
    crate::VECTORS
        .iter()
        .map(|(name, text)| report::file(&mut driver, name, text))
        .collect()
}

/// A file that names `names`, under the header.
fn file(names: &[&str]) -> String {
    let mut text = HEADER.to_owned();
    for name in names {
        text.push_str(name);
        text.push('\n');
    }
    text
}

/// The five vectors that pass on the stand-in, in the order of their names.
const PASSING: [&str; 5] = [
    "a-change-that-no-answer-shows-for-three-steps",
    "a-name-bound-in-one-step-and-used-in-a-later-one",
    "a-read-that-changes-two-steps-after-it-was-stated",
    "a-refusal-with-its-code-and-rule",
    "a-send-and-its-reads",
];

/// A vector the file names that is now out of scope is one finding at its line, and one that
/// fails gets no second.
///
/// Scenario: the tool's twelve own vectors, replayed through the stand-in driver, held to a
/// file that names, on its lines 5 to 11, the five that pass, one that is out of scope at a
/// `courier` step (`out-of-scope-at-an-input-not-built`), and one that fails at a step's
/// answer (`fails-at-a-step-s-answer`).
///
/// Expected behavior:
/// - the findings are one, whole: the vector out of scope, at the file's line 11, with its
///   step and what is not built, and the fix to mend the kernel;
/// - the vector that fails, which has a finding of its own, gives none here.
#[test]
fn a_named_vector_now_out_of_scope_is_one_finding_and_a_failed_one_gets_no_second() {
    let mut named = PASSING.to_vec();
    named.extend([
        "fails-at-a-step-s-answer",
        "out-of-scope-at-an-input-not-built",
    ]);
    let text = file(&named);

    let found = floor::findings("spec/passed.txt", &text, &run(), "spec/vectors");

    assert_eq!(
        found,
        [
            "[replay] spec/passed.txt:11: The vector `out-of-scope-at-an-input-not-built` passed, and is now out of scope at step 2, where `courier` is not built. — fix: Mend the kernel so that the vector passes again; a vector that passed stays passed."
        ]
    );
}

/// A vector that passes and that the file does not name is one finding, and a named one that
/// passes is none.
///
/// Scenario: the tool's twelve own vectors, replayed through the stand-in driver, held to a
/// file that names four of the five that pass, all but `a-send-and-its-reads`.
///
/// Expected behavior:
/// - the findings are one, whole: `a-send-and-its-reads` at the file's line 1, with the fix
///   that writes the file over the vectors that were given.
#[test]
fn a_vector_that_passes_unnamed_is_one_finding_and_a_named_one_that_passes_is_none() {
    let text = file(&PASSING[..4]);

    let found = floor::findings("spec/passed.txt", &text, &run(), "spec/vectors");

    assert_eq!(
        found,
        [
            "[replay] spec/passed.txt:1: The vector `a-send-and-its-reads` passes, and the file does not name it. — fix: Run `cargo run -q -p replay -- --write spec/passed.txt spec/vectors`, and commit what it writes."
        ]
    );
}

/// The finding of a name of no vector, at the floor's `line`, over `spec/vectors`.
fn no_vector(line: usize, name: &str) -> String {
    format!(
        "[replay] spec/passed.txt:{line}: The file names `{name}`, and no vector of `spec/vectors` is named so. — fix: Run `cargo run -q -p replay -- --write spec/passed.txt spec/vectors`, which drops each name of no vector, and commit what it writes."
    )
}

/// A name of no vector is one finding at its line, and a name of a vector given is none,
/// whatever the vector's result.
///
/// Scenario: the tool's twelve own vectors, replayed through the stand-in driver, held to a
/// file that names, on its lines 5 to 11, the five that pass, the one written to break the form
/// and one that fails at a read; then three names of no vector: one with the file's extension,
/// one mistyped, and one left by a vector since recorded under another name.
///
/// Expected behavior:
/// - the findings are three, whole, one for each name of no vector, at the file's lines 12, 13
///   and 14, with the fix that writes the file over the vectors that were given;
/// - the vector not in the form and the one that fails, which have findings of their own, give
///   none here.
#[test]
fn a_name_of_no_vector_is_one_finding_at_its_line_and_a_name_of_a_vector_given_is_none() {
    let mut named = PASSING.to_vec();
    named.extend([
        "breaks-the-form",
        "fails-at-a-read-after-a-step",
        "a-send-and-its-reads.jsonl",
        "a-refusal-with-its-code-and-rul",
        "a-message-sent-and-read",
    ]);
    let text = file(&named);

    let found = floor::findings("spec/passed.txt", &text, &run(), "spec/vectors");

    assert_eq!(
        found,
        [
            no_vector(12, "a-send-and-its-reads.jsonl"),
            no_vector(13, "a-refusal-with-its-code-and-rul"),
            no_vector(14, "a-message-sent-and-read"),
        ]
    );
}

/// The file written keeps each name of a vector given, whatever its result, adds each vector
/// that passed, and drops the rest.
///
/// Scenario: the tool's twelve own vectors, replayed through the stand-in driver, written into
/// a file that names four vectors, `out-of-scope-at-a-read-not-built`, which is out of scope,
/// `a-send-and-its-reads`, which passes, `fails-at-a-step-s-answer`, which fails, and
/// `breaks-the-form`, which is not in the form; and two names of no vector, one with the
/// file's extension and one left by a vector since recorded under another name.
///
/// Expected behavior:
/// - the text written is the header, then the five that pass and the three named that do not,
///   each once, in the order of their names, and neither name of no vector;
/// - a run held to that text gives one finding, whole: the vector out of scope, at the file's
///   line 12.
#[test]
fn the_file_written_keeps_each_name_of_a_vector_given_adds_each_that_passed_and_drops_the_rest() {
    let vectors = run();
    let before = file(&[
        "out-of-scope-at-a-read-not-built",
        "a-send-and-its-reads",
        "fails-at-a-step-s-answer",
        "breaks-the-form",
        "a-send-and-its-reads.jsonl",
        "a-message-sent-and-read",
    ]);

    let after = floor::written(&before, &vectors);

    let mut wanted = PASSING.to_vec();
    wanted.extend([
        "breaks-the-form",
        "fails-at-a-step-s-answer",
        "out-of-scope-at-a-read-not-built",
    ]);
    assert_eq!(after, file(&wanted));
    assert_eq!(
        floor::findings("spec/passed.txt", &after, &vectors, "spec/vectors"),
        [
            "[replay] spec/passed.txt:12: The vector `out-of-scope-at-a-read-not-built` passed, and is now out of scope at step 1 read {\"seat\": \"agent/ana\"}, where `read seat` is not built. — fix: Mend the kernel so that the vector passes again; a vector that passed stays passed."
        ]
    );
}

/// A floor left by a renamed vector breaks until it is written, and then gives no finding.
///
/// Scenario: the tool's twelve own vectors, replayed through the stand-in driver, held to a
/// file that names four of the five that pass and, on its line 9, the name that
/// `a-send-and-its-reads` bore before it was recorded under its present one; then the same file
/// once the replayer has written it.
///
/// Expected behavior:
/// - as it stands, the file gives two findings, whole: `a-send-and-its-reads`, which passes
///   unnamed, at line 1, and the name left behind, of no vector, at line 9;
/// - the file written names the five that pass, and nothing else;
/// - held to the file written, the run gives no finding.
#[test]
fn a_floor_left_by_a_renamed_vector_breaks_until_it_is_written_and_then_gives_no_finding() {
    let vectors = run();
    let mut named = PASSING[..4].to_vec();
    named.push("a-message-sent-and-read");
    let left = file(&named);

    let found = floor::findings("spec/passed.txt", &left, &vectors, "spec/vectors");
    let after = floor::written(&left, &vectors);

    assert_eq!(
        found,
        [
            "[replay] spec/passed.txt:1: The vector `a-send-and-its-reads` passes, and the file does not name it. — fix: Run `cargo run -q -p replay -- --write spec/passed.txt spec/vectors`, and commit what it writes.".to_owned(),
            no_vector(9, "a-message-sent-and-read"),
        ]
    );
    assert_eq!(after, file(&PASSING));
    assert_eq!(
        floor::findings("spec/passed.txt", &after, &vectors, "spec/vectors"),
        Vec::<String>::new()
    );
}

/// A line that opens with `#`, or holds nothing, names no vector.
///
/// Scenario: a file whose text is the header, an empty line, a name, a line of spaces and a
/// line `#` with a name after it.
///
/// Expected behavior:
/// - the one name read is `a-send-and-its-reads`, at its line, 6.
#[test]
fn a_line_that_opens_with_a_hash_or_holds_nothing_names_no_vector() {
    let text = format!("{HEADER}\na-send-and-its-reads\n   \n# a-refusal-with-its-code-and-rule\n");

    assert_eq!(
        floor::names(&text),
        [(6, "a-send-and-its-reads".to_owned())]
    );
}

/// A run fails where a vector failed or the file was breached, and only there.
///
/// Scenario: the tool's five own vectors that pass, replayed through the stand-in driver,
/// alone and then with a breach of the file; and the tool's twelve, one of which fails, with
/// no breach.
///
/// Expected behavior:
/// - the five alone with no breach have not failed;
/// - the five with one breach have failed;
/// - the twelve, with a vector that failed and no breach, have failed.
#[test]
fn a_run_fails_where_a_vector_failed_or_the_file_was_breached_and_only_there() {
    let all = run();
    let passing: Vec<Vector> = all
        .iter()
        .filter(|vector| vector.word() == "passed")
        .cloned()
        .collect();

    assert!(!floor::failed(&passing, &[]));
    assert!(floor::failed(&passing, &["a breach".to_owned()]));
    assert!(floor::failed(&all, &[]));
}
