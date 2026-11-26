// SPDX-License-Identifier: Apache-2.0
//! The floor under the replay: a run held to the file of the vectors that pass and to the kit
//! beside it, and that file written, over the tool's own vectors replayed through the stand-in
//! driver.

use std::path::Path;

use replay::floor::{self, HEADER, Kit};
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

/// The kit of the tool's own vectors, as the folder `spec/vectors` would hold them.
fn kit() -> Kit {
    Kit {
        folder: "spec/vectors".to_owned(),
        names: crate::VECTORS
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect(),
    }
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
/// answer (`fails-at-a-step-s-answer`); the kit holds the twelve.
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

    let found = floor::findings("spec/passed.txt", &text, &run(), &kit());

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
/// file that names four of the five that pass, all but `a-send-and-its-reads`; the kit holds
/// the twelve.
///
/// Expected behavior:
/// - the findings are one, whole: `a-send-and-its-reads` at the file's line 1, with the fix
///   that writes the file over the vectors that were given.
#[test]
fn a_vector_that_passes_unnamed_is_one_finding_and_a_named_one_that_passes_is_none() {
    let text = file(&PASSING[..4]);

    let found = floor::findings("spec/passed.txt", &text, &run(), &kit());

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
/// and one that fails at a read; then three names of no vector of the kit, which holds the
/// twelve: one with the file's extension, one mistyped, and one left by a vector since recorded
/// under another name.
///
/// Expected behavior:
/// - the findings are three, whole, one for each name of no vector, at the file's lines 12, 13
///   and 14, with the fix that writes the file over the kit's folder;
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

    let found = floor::findings("spec/passed.txt", &text, &run(), &kit());

    assert_eq!(
        found,
        [
            no_vector(12, "a-send-and-its-reads.jsonl"),
            no_vector(13, "a-refusal-with-its-code-and-rul"),
            no_vector(14, "a-message-sent-and-read"),
        ]
    );
}

/// A run over some of the kit judges the names of the rest by the kit alone.
///
/// Scenario: of the tool's own vectors, `a-send-and-its-reads` alone, replayed through the
/// stand-in driver and given as `spec/vectors/a-send-and-its-reads.jsonl`, held to a file that
/// names the five that pass and, on its line 10, a name of no vector of the kit, which holds
/// the twelve.
///
/// Expected behavior:
/// - the findings are one, whole: the name of no vector of the kit, at line 10, whose fix
///   writes the file over the kit's folder and not over the one vector given;
/// - none of the four names of vectors not given, which the kit holds, is a finding.
#[test]
fn a_run_over_some_of_the_kit_judges_the_names_of_the_rest_by_the_kit_alone() {
    let one: Vec<Vector> = run()
        .into_iter()
        .filter(|vector| vector.name == "a-send-and-its-reads")
        .collect();
    let mut named = PASSING.to_vec();
    named.push("a-message-sent-and-read");

    let found = floor::findings("spec/passed.txt", &file(&named), &one, &kit());

    assert_eq!(found, [no_vector(10, "a-message-sent-and-read")]);
}

/// The file written keeps each name of a vector given, whatever its result, adds each vector
/// that passed, and drops the rest.
///
/// Scenario: the tool's twelve own vectors, replayed through the stand-in driver, written into
/// a file that names four vectors, `out-of-scope-at-a-read-not-built`, which is out of scope,
/// `a-send-and-its-reads`, which passes, `fails-at-a-step-s-answer`, which fails, and
/// `breaks-the-form`, which is not in the form; and two names of no vector of the kit, which
/// holds the twelve, one with the file's extension and one left by a vector since recorded
/// under another name.
///
/// Expected behavior:
/// - the text written is the header, then the five that pass and the three named that do not,
///   each once, in the order of their names, and neither name of no vector;
/// - the names dropped are the two of no vector, in their order;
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

    let after = floor::written(&before, &vectors, &kit());

    let mut wanted = PASSING.to_vec();
    wanted.extend([
        "breaks-the-form",
        "fails-at-a-step-s-answer",
        "out-of-scope-at-a-read-not-built",
    ]);
    assert_eq!(after.text, file(&wanted));
    assert_eq!(
        after.dropped,
        ["a-message-sent-and-read", "a-send-and-its-reads.jsonl"]
    );
    assert_eq!(
        floor::findings("spec/passed.txt", &after.text, &vectors, &kit()),
        [
            "[replay] spec/passed.txt:12: The vector `out-of-scope-at-a-read-not-built` passed, and is now out of scope at step 1 read {\"seat\": \"agent/ana\"}, where `read seat` is not built. — fix: Mend the kernel so that the vector passes again; a vector that passed stays passed."
        ]
    );
}

/// The file written over some of the kit keeps each name not given that the kit holds, and
/// says each name it drops.
///
/// Scenario: of the tool's own vectors, `a-send-and-its-reads` alone, which passes, replayed
/// through the stand-in driver from `spec/vectors/a-send-and-its-reads.jsonl` and written into
/// `spec/passed.txt`, which names the other four that pass, `out-of-scope-at-a-read-not-built`,
/// which the kit holds and the run did not give, and `a-message-sent-and-read`, which the kit,
/// holding the twelve, does not hold.
///
/// Expected behavior:
/// - the text written is the header, then the five that pass and
///   `out-of-scope-at-a-read-not-built`, in the order of their names;
/// - the notes are one, whole, for `a-message-sent-and-read`: `spec/passed.txt` no longer names
///   it, and `spec/vectors` holds no vector of that name.
#[test]
fn the_file_written_over_some_of_the_kit_keeps_each_name_not_given_and_says_each_it_drops() {
    let mut driver = StandIn::default();
    let one = [report::file(
        &mut driver,
        "spec/vectors/a-send-and-its-reads.jsonl",
        crate::vector("a-send-and-its-reads"),
    )];
    let mut named = PASSING[..4].to_vec();
    named.extend([
        "out-of-scope-at-a-read-not-built",
        "a-message-sent-and-read",
    ]);

    let after = floor::write(
        "spec/passed.txt",
        &file(&named),
        &one,
        &kit(),
        Path::new("/r"),
    );

    let mut wanted = PASSING.to_vec();
    wanted.push("out-of-scope-at-a-read-not-built");
    assert_eq!(
        after,
        Ok((
            file(&wanted),
            vec![
                "`spec/passed.txt` no longer names `a-message-sent-and-read`: `spec/vectors` holds no vector of that name.".to_owned()
            ]
        ))
    );
}

/// A floor left by a renamed vector breaks until it is written, and then gives no finding.
///
/// Scenario: the tool's twelve own vectors, replayed through the stand-in driver, held to a
/// file that names four of the five that pass and, on its line 9, the name that
/// `a-send-and-its-reads` bore before it was recorded under its present one; then the same file
/// once the replayer has written it. The kit holds the twelve.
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

    let found = floor::findings("spec/passed.txt", &left, &vectors, &kit());
    let after = floor::written(&left, &vectors, &kit());

    assert_eq!(
        found,
        [
            "[replay] spec/passed.txt:1: The vector `a-send-and-its-reads` passes, and the file does not name it. — fix: Run `cargo run -q -p replay -- --write spec/passed.txt spec/vectors`, and commit what it writes.".to_owned(),
            no_vector(9, "a-message-sent-and-read"),
        ]
    );
    assert_eq!(after.text, file(&PASSING));
    assert_eq!(
        floor::findings("spec/passed.txt", &after.text, &vectors, &kit()),
        Vec::<String>::new()
    );
}

/// The kit of a file of the vectors that pass is the folder `vectors` beside it.
///
/// Scenario: a table of files: `spec/passed.txt`, `passed.txt` in the folder a run starts in,
/// and `/a/b/floor.txt`. What varies is the file.
///
/// Expected behavior:
/// - their kits are `spec/vectors`, `vectors` and `/a/b/vectors`.
#[test]
fn the_kit_of_a_file_of_the_vectors_that_pass_is_the_folder_vectors_beside_it() {
    for (file, folder) in [
        ("spec/passed.txt", "spec/vectors"),
        ("passed.txt", "vectors"),
        ("/a/b/floor.txt", "/a/b/vectors"),
    ] {
        assert_eq!(floor::folder(file), folder, "{file}");
    }
}

/// A vector to write from outside the kit is refused by its path, and one of the kit's folder
/// is not, written with a `.` or without.
///
/// Scenario: six of the tool's own vectors' texts, replayed through the stand-in driver from six
/// paths, in a run started in `/r`: `spec/vectors/a-send-and-its-reads.jsonl`,
/// `./spec/vectors/a-refusal-with-its-code-and-rule.jsonl`,
/// `/r/spec/vectors/a-change-that-no-answer-shows-for-three-steps.jsonl` and
/// `spec/x/../vectors/a-name-bound-in-one-step-and-used-in-a-later-one.jsonl`, files of the
/// kit's folder written four ways; `tmp/a-send-and-its-reads.jsonl`, of another folder; and
/// `spec/vectors/a-message-sent-and-read.jsonl`, in the kit's folder but of no vector the kit
/// holds; each written into an empty `spec/passed.txt`, first the four of the kit alone, then
/// all six.
///
/// Expected behavior:
/// - the four of the kit are written, naming all four, with no note;
/// - the six are refused, whole: the refusal names the last two by their paths, in their
///   order, and its fix gives the kit's folder.
#[test]
fn a_vector_to_write_from_outside_the_kit_is_refused_by_its_path() {
    let mut driver = StandIn::default();
    let send = crate::vector("a-send-and-its-reads");
    let vectors: Vec<Vector> = [
        ("spec/vectors/a-send-and-its-reads.jsonl", send),
        (
            "./spec/vectors/a-refusal-with-its-code-and-rule.jsonl",
            crate::vector("a-refusal-with-its-code-and-rule"),
        ),
        (
            "/r/spec/vectors/a-change-that-no-answer-shows-for-three-steps.jsonl",
            crate::vector("a-change-that-no-answer-shows-for-three-steps"),
        ),
        (
            "spec/x/../vectors/a-name-bound-in-one-step-and-used-in-a-later-one.jsonl",
            crate::vector("a-name-bound-in-one-step-and-used-in-a-later-one"),
        ),
        ("tmp/a-send-and-its-reads.jsonl", send),
        ("spec/vectors/a-message-sent-and-read.jsonl", send),
    ]
    .iter()
    .map(|(path, text)| report::file(&mut driver, path, text))
    .collect();

    let from = Path::new("/r");
    let inside = floor::write(
        "spec/passed.txt",
        "",
        vectors.get(..4).unwrap_or(&[]),
        &kit(),
        from,
    );
    let all = floor::write("spec/passed.txt", "", &vectors, &kit(), from);

    assert_eq!(
        inside,
        Ok((
            file(&[
                "a-change-that-no-answer-shows-for-three-steps",
                "a-name-bound-in-one-step-and-used-in-a-later-one",
                "a-refusal-with-its-code-and-rule",
                "a-send-and-its-reads",
            ]),
            Vec::new()
        ))
    );
    assert_eq!(
        all,
        Err("`--write` takes only vectors of the kit, the files of `spec/vectors`, and was given `tmp/a-send-and-its-reads.jsonl`, `spec/vectors/a-message-sent-and-read.jsonl`. — fix: Give `spec/vectors`, or files of it.".to_owned())
    );
}

/// The repository's floor opens with the header the replayer writes.
///
/// Scenario: `spec/passed.txt` as the repository holds it, and the header that a write puts
/// above the names.
///
/// Expected behavior:
/// - the file's first lines are the header, whole.
#[test]
fn the_repository_s_floor_opens_with_the_header_the_replayer_writes() {
    let held = include_str!("../../../../spec/passed.txt");

    assert_eq!(held.get(..HEADER.len()), Some(HEADER));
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
