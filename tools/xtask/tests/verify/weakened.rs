// SPDX-License-Identifier: Apache-2.0
//! `TEST-016`: a test removed, skipped or loosened, in Rust and in Python,
//! each with a case that must fail and a control that passes, replayed from
//! the recorded cases of `cases/known/` as `known.rs` reads them; and the
//! facts of tests that ast-grep gives, from `cases/known/facts.txt`.

use xtask::known::facts::{Test, tests};

use crate::known::{NONE, replayed};

#[test]
fn a_rust_test_removed_without_a_trailer_is_test_016() {
    assert_eq!(
        replayed(include_str!("cases/known/test-removed.txt")),
        ["[TEST-016] tools/xtask/src/finding.rs:1"]
    );
}

#[test]
fn a_trailer_that_names_the_removed_test_answers_for_it() {
    assert_eq!(
        replayed(include_str!("cases/known/test-removed-named.txt")),
        NONE
    );
}

#[test]
fn a_trailer_that_names_another_test_does_not_answer_for_this_one() {
    assert_eq!(
        replayed(include_str!("cases/known/test-removed-other-named.txt")),
        ["[TEST-016] tools/xtask/src/finding.rs:1"]
    );
}

#[test]
fn a_renamed_test_is_a_removal() {
    assert_eq!(
        replayed(include_str!("cases/known/test-renamed.txt")),
        ["[TEST-016] tools/xtask/src/finding.rs:1"]
    );
}

#[test]
fn a_rust_test_marked_to_be_skipped_is_test_016() {
    assert_eq!(
        replayed(include_str!("cases/known/test-skipped.txt")),
        ["[TEST-016] tools/xtask/src/finding.rs:255"]
    );
}

#[test]
fn a_rust_test_with_an_assertion_removed_is_test_016() {
    assert_eq!(
        replayed(include_str!("cases/known/test-loosened.txt")),
        ["[TEST-016] tools/xtask/src/finding.rs:246"]
    );
}

#[test]
fn a_test_under_a_wrapped_attribute_removed_without_a_trailer_is_test_016() {
    assert_eq!(
        replayed(include_str!("cases/known/test-removed-wrapped.txt")),
        ["[TEST-016] tools/xtask/src/rules/planted/wrapped.rs:1"]
    );
}

#[test]
fn a_trailer_that_names_the_test_under_a_wrapped_attribute_answers_for_it() {
    assert_eq!(
        replayed(include_str!("cases/known/test-removed-wrapped-named.txt")),
        NONE
    );
}

#[test]
fn a_python_test_removed_without_a_trailer_is_test_016() {
    assert_eq!(
        replayed(include_str!("cases/known/py-removed.txt")),
        ["[TEST-016] models/reference/tests/test_switches.py:1"]
    );
}

#[test]
fn a_trailer_that_names_the_removed_python_test_answers_for_it() {
    assert_eq!(
        replayed(include_str!("cases/known/py-removed-named.txt")),
        NONE
    );
}

#[test]
fn a_python_test_marked_to_be_skipped_is_test_016() {
    assert_eq!(
        replayed(include_str!("cases/known/py-skipped.txt")),
        ["[TEST-016] models/reference/tests/test_switches.py:98"]
    );
}

#[test]
fn a_python_test_with_an_assertion_removed_is_test_016() {
    assert_eq!(
        replayed(include_str!("cases/known/py-loosened.txt")),
        ["[TEST-016] models/reference/tests/test_switches.py:82"]
    );
}

/// What ast-grep printed with the rules of the facts over the four sample
/// files of `cases/known/facts.txt`.
fn scanned() -> std::collections::BTreeMap<String, Vec<Test>> {
    let case = include_str!("cases/known/facts.txt");
    let (_, scan) = case.split_once("--json=stream").unwrap_or_default();
    tests(scan)
}

fn test(name: &str, line: u32, oracles: usize) -> Test {
    Test {
        name: name.to_owned(),
        line,
        oracles,
        skipped: false,
    }
}

fn skipped(name: &str, line: u32, oracles: usize) -> Test {
    Test {
        skipped: true,
        ..test(name, line, oracles)
    }
}

#[test]
fn each_rust_test_has_its_modules_its_oracles_and_its_skip() {
    assert_eq!(
        scanned().get("facts.rs").cloned().unwrap_or_default(),
        [
            skipped("tests::ignored", 8, 2),
            test("tests::inner::in_a_module", 15, 1),
            test("tests::panics_with_its_message", 22, 2),
            test("tests::asserts_nothing", 25, 0),
            skipped("tests::skipped_on_windows", 30, 1),
            test("tests::with_arguments", 33, 1),
            skipped("off::compiled_on_unix_alone", 45, 1),
        ]
    );
}

#[test]
fn each_form_of_a_skip_and_of_an_expected_panic_is_read_and_a_look_alike_is_not() {
    assert_eq!(
        scanned().get("forms.rs").cloned().unwrap_or_default(),
        [
            skipped("tests::ignored_bare", 9, 1),
            skipped("tests::ignored_with_a_reason", 15, 1),
            skipped("tests::ignored_with_a_reason_wrapped", 22, 1),
            skipped("tests::ignored_on_windows", 28, 1),
            skipped("tests::ignored_on_two_machines", 37, 1),
            test("tests::panics_bare", 43, 1),
            test("tests::panics_with_its_message", 49, 2),
            test("tests::panics_with_a_long_message", 57, 2),
            test("tests::panics_off_miri", 63, 1),
            test("tests::panics_with_its_message_off_miri", 69, 2),
            test("tests::panics_with_a_long_message_off_miri", 78, 2),
            test("tests::looks_ignored", 84, 1),
            test("tests::quotes_the_attributes_in_its_doc", 90, 1),
            test("tests::holds_the_words_in_a_string", 96, 1),
        ]
    );
}

#[test]
fn each_python_test_pytest_collects_has_its_class_its_oracles_and_its_skip() {
    assert_eq!(
        scanned().get("test_facts.py").cloned().unwrap_or_default(),
        [
            test("test_first", 11, 2),
            skipped("test_second", 17, 1),
            test("TestGroup::test_third", 22, 2),
            skipped("TestGroup::test_fourth", 27, 1),
            skipped("TestGroup::test_fifth", 30, 0),
            test("TestGroup::test_sixth", 33, 2),
            skipped("TestSkipped::test_seventh", 42, 1),
            test("test_eighth", 52, 1),
        ]
    );
}

#[test]
fn a_pytestmark_that_names_a_skip_skips_every_test_of_its_module() {
    assert_eq!(
        scanned().get("test_marked.py").cloned().unwrap_or_default(),
        [skipped("test_one", 9, 1), skipped("test_two", 13, 1)]
    );
}
