// SPDX-License-Identifier: Apache-2.0
//! `TEST-016`: a test removed, skipped or loosened, in Rust and in Python,
//! each with a case that must fail and a control that passes, replayed from
//! the recorded cases of `cases/known/` as `known.rs` reads them; and the
//! facts of tests that ast-grep gives, from `cases/known/facts.txt`.

use xtask::known::facts::{Test, tests};

use crate::known::{NONE, replayed};

/// A Rust test removed without a trailer is `TEST-016`.
///
/// Scenario: a recorded change removes the test `tests::a_finding_exits_one`
/// of the tool's `finding.rs`, which the base holds, and no commit of the branch
/// carries a trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at `tools/xtask/src/finding.rs:1`.
#[test]
fn a_rust_test_removed_without_a_trailer_is_test_016() {
    assert_eq!(
        replayed(include_str!("cases/known/test-removed.txt")),
        ["[TEST-016] tools/xtask/src/finding.rs:1"]
    );
}

/// A trailer that names the removed test answers for it.
///
/// Scenario: the same removal, and a commit of the branch carries a
/// `Test-Change` trailer that names
/// `tools/xtask/src/finding.rs::tests::a_finding_exits_one`.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_trailer_that_names_the_removed_test_answers_for_it() {
    assert_eq!(
        replayed(include_str!("cases/known/test-removed-named.txt")),
        NONE
    );
}

/// A trailer that names another test does not answer for this one.
///
/// Scenario: the same removal, and a commit of the branch carries a
/// `Test-Change` trailer that names the test
/// `tests::a_failed_tool_alone_exits_two` of the same file.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at `tools/xtask/src/finding.rs:1`.
#[test]
fn a_trailer_that_names_another_test_does_not_answer_for_this_one() {
    assert_eq!(
        replayed(include_str!("cases/known/test-removed-other-named.txt")),
        ["[TEST-016] tools/xtask/src/finding.rs:1"]
    );
}

/// A renamed test is a removal.
///
/// Scenario: a recorded change renames the test `tests::a_finding_exits_one`
/// of the tool's `finding.rs`, and no commit of the branch carries a trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at `tools/xtask/src/finding.rs:1`, for the test under
///   its old name.
#[test]
fn a_renamed_test_is_a_removal() {
    assert_eq!(
        replayed(include_str!("cases/known/test-renamed.txt")),
        ["[TEST-016] tools/xtask/src/finding.rs:1"]
    );
}

/// A Rust test marked to be skipped is `TEST-016`.
///
/// Scenario: a recorded change marks the test
/// `tests::a_failed_tool_alone_exits_two` of the tool's `finding.rs` to be
/// skipped, and no commit of the branch carries a trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at `tools/xtask/src/finding.rs:255`.
#[test]
fn a_rust_test_marked_to_be_skipped_is_test_016() {
    assert_eq!(
        replayed(include_str!("cases/known/test-skipped.txt")),
        ["[TEST-016] tools/xtask/src/finding.rs:255"]
    );
}

/// A Rust test with an assertion removed is `TEST-016`.
///
/// Scenario: a recorded change removes one of the two assertions of the test
/// `tests::a_finding_exits_one` of the tool's `finding.rs`, and no commit of
/// the branch carries a trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at `tools/xtask/src/finding.rs:246`.
#[test]
fn a_rust_test_with_an_assertion_removed_is_test_016() {
    assert_eq!(
        replayed(include_str!("cases/known/test-loosened.txt")),
        ["[TEST-016] tools/xtask/src/finding.rs:246"]
    );
}

/// A test under a wrapped attribute, removed without a trailer, is `TEST-016`.
///
/// Scenario: a recorded change removes a planted test whose attribute is
/// wrapped over several lines, `tests::a_test_under_a_wrapped_attribute`, and
/// no commit of the branch carries a trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at `tools/xtask/src/rules/planted/wrapped.rs:1`.
#[test]
fn a_test_under_a_wrapped_attribute_removed_without_a_trailer_is_test_016() {
    assert_eq!(
        replayed(include_str!("cases/known/test-removed-wrapped.txt")),
        ["[TEST-016] tools/xtask/src/rules/planted/wrapped.rs:1"]
    );
}

/// A trailer that names the test under a wrapped attribute answers for it.
///
/// Scenario: the same removal, and a commit of the branch carries a
/// `Test-Change` trailer that names the test.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_trailer_that_names_the_test_under_a_wrapped_attribute_answers_for_it() {
    assert_eq!(
        replayed(include_str!("cases/known/test-removed-wrapped-named.txt")),
        NONE
    );
}

/// A Python test removed without a trailer is `TEST-016`.
///
/// Scenario: a recorded change removes the test
/// `test_c2_a_gated_act_outlives_its_author` of
/// `models/reference/tests/test_switches.py`, which the base holds, and no
/// commit of the branch carries a trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at `models/reference/tests/test_switches.py:1`.
#[test]
fn a_python_test_removed_without_a_trailer_is_test_016() {
    assert_eq!(
        replayed(include_str!("cases/known/py-removed.txt")),
        ["[TEST-016] models/reference/tests/test_switches.py:1"]
    );
}

/// A trailer that names the removed Python test answers for it.
///
/// Scenario: the same removal, and a commit of the branch carries a
/// `Test-Change` trailer that names the test.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_trailer_that_names_the_removed_python_test_answers_for_it() {
    assert_eq!(
        replayed(include_str!("cases/known/py-removed-named.txt")),
        NONE
    );
}

/// A Python test marked to be skipped is `TEST-016`.
///
/// Scenario: a recorded change marks the test
/// `test_c3_a_former_holder_at_a_resource` of
/// `models/reference/tests/test_switches.py` to be skipped, and no commit of
/// the branch carries a trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at `models/reference/tests/test_switches.py:98`.
#[test]
fn a_python_test_marked_to_be_skipped_is_test_016() {
    assert_eq!(
        replayed(include_str!("cases/known/py-skipped.txt")),
        ["[TEST-016] models/reference/tests/test_switches.py:98"]
    );
}

/// A Python test with an assertion removed is `TEST-016`.
///
/// Scenario: a recorded change removes one of the two assertions of the test
/// `test_c2_a_gated_act_outlives_its_author` of
/// `models/reference/tests/test_switches.py`, and no commit of the branch
/// carries a trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at `models/reference/tests/test_switches.py:82`.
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

/// Each Rust test has its modules, its oracles and its skip.
///
/// Scenario: what ast-grep printed, with the rules of the facts of tests, over a
/// sample Rust file: a test that is ignored, one in an inner module, one that
/// panics with its message, one that asserts nothing, one skipped on Windows,
/// one with arguments, and one in a module compiled on Unix alone.
///
/// Expected behavior:
/// - the file's tests are, in order, each with its line, its count of oracles
///   and its skip: `tests::ignored` at 8, with 2, skipped;
///   `tests::inner::in_a_module` at 15, with 1;
///   `tests::panics_with_its_message` at 22, with 2; `tests::asserts_nothing`
///   at 25, with 0; `tests::skipped_on_windows` at 30, with 1, skipped;
///   `tests::with_arguments` at 33, with 1; and
///   `off::compiled_on_unix_alone` at 45, with 1, skipped.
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

/// Each form of a skip and of an expected panic is read, and a look-alike is not.
///
/// Scenario: what ast-grep printed, with the rules of the facts of tests, over a
/// sample Rust file that holds each form of `#[ignore]` and of
/// `#[should_panic]`: bare, with a reason or a message, wrapped, and under
/// `cfg_attr`; and three tests that look alike: one under an attribute that
/// only looks like `ignore`, one whose doc quotes the attributes, and one that
/// holds their words in a string.
///
/// Expected behavior:
/// - the file's fourteen tests are read in order, each at its line;
/// - the five forms of `#[ignore]` are each read as skipped, with one oracle;
/// - each form of `#[should_panic]`, under `cfg_attr` too, is read as one
///   oracle, and its message as a second;
/// - the three look-alikes are each read as a test not skipped, with one
///   oracle.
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

/// Each Python test that pytest collects has its class, its oracles and its skip.
///
/// Scenario: what ast-grep printed, with the rules of the facts of tests, over a
/// sample Python file of tests: tests at the top, tests of a class
/// `TestGroup`, a test of a class `TestSkipped` marked skipped, and some tests
/// marked skipped one by one.
///
/// Expected behavior:
/// - the file's tests are, in order, each with its line, its count of oracles
///   and its skip: `test_first` at 11, with 2; `test_second` at 17, with 1,
///   skipped; `TestGroup::test_third` at 22, with 2; `TestGroup::test_fourth`
///   at 27, with 1, skipped; `TestGroup::test_fifth` at 30, with 0, skipped;
///   `TestGroup::test_sixth` at 33, with 2; `TestSkipped::test_seventh` at 42,
///   with 1, skipped; and `test_eighth` at 52, with 1.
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

/// A `pytestmark` that names a skip skips every test of its module.
///
/// Scenario: what ast-grep printed, with the rules of the facts of tests, over a
/// sample Python module of two tests whose `pytestmark` names a skip.
///
/// Expected behavior:
/// - its two tests, `test_one` at line 9 and `test_two` at line 13, are each
///   skipped, with one oracle.
#[test]
fn a_pytestmark_that_names_a_skip_skips_every_test_of_its_module() {
    assert_eq!(
        scanned().get("test_marked.py").cloned().unwrap_or_default(),
        [skipped("test_one", 9, 1), skipped("test_two", 13, 1)]
    );
}
