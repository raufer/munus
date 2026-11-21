// SPDX-License-Identifier: Apache-2.0
//! `TEST-016` over a whole module of tests, and over what counts as an
//! assertion and a reason: a file compiled out, a `mod` line switched off or
//! taken away, the file that declares a module deleted or renamed, an item
//! under `cfg` in a test's body, an assertion named by its path, an emptied
//! `expected`, a trailer with no reason, and a path that holds a space; each
//! replayed from a recorded case of `cases/known/`.

use crate::known::{NONE, recorded, replayed};

/// The five tests of the replayer's `form.rs`, at their lines.
const FORM: [u32; 5] = [22, 43, 78, 135, 161];

/// The head of the `TEST-016` finding at each line of `form.rs`.
fn form_at(lines: &[u32]) -> Vec<String> {
    lines
        .iter()
        .map(|line| format!("[TEST-016] tools/replay/tests/replay/form.rs:{line}"))
        .collect()
}

/// An inner attribute that compiles a file of tests out skips each of its tests.
///
/// Scenario: a recorded change puts `#![cfg(any())]` at the top of the
/// replayer's `tests/replay/form.rs`, a file of five tests, with no trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at each of the five tests, two lines down from where
///   they stood.
#[test]
fn an_inner_attribute_that_compiles_a_file_of_tests_out_skips_each_test() {
    assert_eq!(
        replayed(include_str!("../cases/known/mod-inner-attribute.txt")),
        form_at(&FORM.map(|line| line + 2))
    );
}

/// A `mod` of tests whose `cfg(test)` becomes a condition that never holds is a finding for each test of its file.
///
/// Scenario: a recorded change turns `#[cfg(test)] mod form;` of the
/// replayer's `tests/replay/main.rs` into `#[cfg(any())] mod form;`, with no
/// trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at each test of `form.rs`;
/// - each says that the change marks `mod form;` of `main.rs` to be skipped.
#[test]
fn a_mod_of_tests_under_a_condition_that_never_holds_is_a_finding_for_each_test() {
    let case = include_str!("../cases/known/mod-declared-off.txt");

    assert_eq!(replayed(case), form_at(&FORM));
    let (_, _, printed) = recorded(case);
    assert!(printed.iter().all(|line| line.contains(
        "The change marks `mod form;` of `tools/replay/tests/replay/main.rs` to be skipped"
    )));
}

/// A deleted `mod tests;` line is a finding for each test of the file it declared.
///
/// Scenario: a recorded change deletes `#[cfg(test)] mod form;` from the
/// replayer's `tests/replay/main.rs`, with no trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at each test of `form.rs`;
/// - each says that the change removes `mod form;` from `main.rs`.
#[test]
fn a_deleted_mod_line_is_a_finding_for_each_test_of_its_file() {
    let case = include_str!("../cases/known/mod-line-deleted.txt");

    assert_eq!(replayed(case), form_at(&FORM));
    let (_, _, printed) = recorded(case);
    assert!(printed.iter().all(|line| {
        line.contains("The change removes `mod form;` from `tools/replay/tests/replay/main.rs`")
    }));
}

/// Deleting a `tests/mod.rs` with its `mod tests;` line removes its own tests and orphans those of the files it declares.
///
/// Scenario: a recorded change deletes a planted module's `tests/mod.rs`,
/// which holds one test and declares `mod cases;`, a file of one test, and
/// the line `mod tests;` that declared it, with no trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - its findings are `TEST-016` at the test of `cases.rs`, which says that
///   the change deletes `tests/mod.rs`, which declares `mod cases;`, and
///   `TEST-016` for the removed test of `tests/mod.rs`.
#[test]
fn deleting_a_tests_mod_rs_removes_its_tests_and_orphans_those_it_declares() {
    let case = include_str!("../cases/known/mod-file-deleted.txt");
    let at = "[TEST-016] tools/xtask/src/rules/planted/holder/tests";

    assert_eq!(
        replayed(case),
        [format!("{at}/cases.rs:11"), format!("{at}/mod.rs:1")]
    );
    let (_, _, printed) = recorded(case);
    assert!(printed.first().is_some_and(|line| line.contains(
        "The change deletes `tools/xtask/src/rules/planted/holder/tests/mod.rs`, which declares `mod cases;`"
    )));
}

/// Renaming an integration test's `main.rs` out of its place orphans every test of the files it declares.
///
/// Scenario: a recorded change renames the replayer's `tests/replay/main.rs`
/// to `tests/replay/all.rs`, which cargo builds no test from, with no
/// trailer; `main.rs` declares `form`, `said`, `stand_in` and `vectors`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - its `TEST-016` findings are one at each test of `form.rs`, `said.rs` and
///   `vectors.rs`, each saying that the change deletes `main.rs`, which
///   declares the file's `mod`.
#[test]
fn renaming_an_integration_test_s_main_rs_orphans_every_test_it_declares() {
    let case = include_str!("../cases/known/mod-root-renamed.txt");

    let found: Vec<String> = replayed(case)
        .into_iter()
        .filter(|head| head.starts_with("[TEST-016]"))
        .collect();

    let files: Vec<&str> = found
        .iter()
        .filter_map(|head| {
            head.rsplit_once('/')
                .and_then(|(_, file)| file.split(':').next())
        })
        .collect();
    assert_eq!(found.get(..5), Some(form_at(&FORM).as_slice()));
    assert!(
        files
            .iter()
            .all(|file| ["form.rs", "said.rs", "vectors.rs"].contains(file)),
        "{files:?}"
    );
    assert_eq!(files.len(), found.len());
    let (_, _, printed) = recorded(case);
    assert!(
        printed
            .iter()
            .filter(|line| line.starts_with("[TEST-016]"))
            .all(|line| line.contains(
                "The change deletes `tools/replay/tests/replay/main.rs`, which declares `mod "
            ))
    );
}

/// A `mod.rs` renamed to the file of its folder's name keeps every test it declares.
///
/// Scenario: a recorded change renames `cli`'s `src/line/mod.rs`, which
/// declares `mod tests;`, to `src/line.rs`, with no trailer.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_mod_rs_renamed_to_its_folder_s_file_keeps_its_tests() {
    assert_eq!(
        replayed(include_str!("../cases/known/mod-renamed-twin.txt")),
        NONE
    );
}

/// An item under `cfg` in a test's body skips nothing, and an assertion named by its path counts.
///
/// Scenario: a recorded change puts `#[cfg(unix)] fn helper() {}` in the body
/// of a planted test; and another turns its `assert_eq!` into
/// `std::assert_eq!`; neither with a trailer.
///
/// Expected behavior:
/// - each replay prints nothing, as the real run did, and exits 0.
#[test]
fn an_item_under_cfg_in_a_body_skips_nothing_and_a_path_assertion_counts() {
    assert_eq!(
        replayed(include_str!("../cases/known/test-cfg-in-body.txt")),
        NONE
    );
    assert_eq!(
        replayed(include_str!("../cases/known/test-std-path.txt")),
        NONE
    );
}

/// An emptied `expected` of `should_panic` loosens its test.
///
/// Scenario: a recorded change turns a planted test's
/// `#[should_panic(expected = "boom")]` into `expected = ""`, with no
/// trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at the test's line of `panics.rs`, which says that it
///   holds 1 oracle where the base holds 2.
#[test]
fn an_emptied_expected_loosens_its_test() {
    let case = include_str!("../cases/known/test-expected-emptied.txt");

    assert_eq!(
        replayed(case),
        ["[TEST-016] tools/xtask/src/rules/planted/panics.rs:14"]
    );
    let (_, _, printed) = recorded(case);
    assert!(
        printed
            .iter()
            .all(|line| line.contains("holds 1 oracle(s) where the base holds 2"))
    );
}

/// A `Test-Change` trailer that names the test and gives no reason answers for nothing.
///
/// Scenario: a recorded change removes the test `tests::a_finding_exits_one`
/// of the tool's `finding.rs`, and its commit carries a `Test-Change` trailer
/// that names it and gives nothing after its name.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at `finding.rs:1`;
/// - it says that the `Test-Change` trailer that names the test gives no
///   reason.
#[test]
fn a_test_change_trailer_with_no_reason_answers_for_nothing() {
    let case = include_str!("../cases/known/test-removed-no-reason.txt");

    assert_eq!(replayed(case), ["[TEST-016] tools/xtask/src/finding.rs:1"]);
    let (_, _, printed) = recorded(case);
    assert!(
        printed
            .iter()
            .all(|line| line
                .contains("and the `Test-Change` trailer that names it gives no reason."))
    );
}

/// A trailer answers for a test in a file whose path holds a space.
///
/// Scenario: a recorded change removes the test `tests::holds` of a planted
/// file whose path holds a space, and its commit carries a `Test-Change`
/// trailer that names the path, the space within it, and the test, with a
/// reason.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_trailer_answers_for_a_test_in_a_file_whose_path_holds_a_space() {
    assert_eq!(
        replayed(include_str!("../cases/known/test-spaced-named.txt")),
        NONE
    );
}
