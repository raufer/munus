// SPDX-License-Identifier: Apache-2.0
//! `TEST-005`, a test's docstring in the one form, with its cases that must
//! fail and its cases that owe nothing. Each case under `cases/docstrings/`
//! was recorded from one real run of `cargo xtask verify --fast` on a scratch
//! branch that planted five modules of tests: it holds what that run printed
//! of one module, what the stage's scan of the crate printed of that module,
//! and the module. The fake machine answers with them, and the run here must
//! print what the real one printed.

use xtask::finding::Exit;
use xtask::known::list::producer_of;

use crate::fake::{Answer, Fake, exits, metadata, run, tool_lines};
use crate::known::{recorded, replayed};

/// The command line by which the stage reads the tests of `tools/xtask`.
const SCAN: &str = "ast-grep scan --config tools/xtask/src/rules/ast-grep/sgconfig.yml --no-ignore dot --no-ignore hidden --globs !.git --rule tools/xtask/src/rules/docstring.yml --json=stream tools/xtask";

/// Returns the line of each finding that the recorded `case` printed, with the
/// test it names, after checking that the line of its planted module holds
/// that test's `fn`.
fn found_at_their_tests(case: &str) -> Vec<(String, String)> {
    let (fake, _, printed) = recorded(case);
    replayed(case)
        .into_iter()
        .zip(printed)
        .map(|(head, line)| {
            let name = line.split('`').nth(1).unwrap_or_default().to_owned();
            let (path, at) = head
                .trim_start_matches("[TEST-005] ")
                .rsplit_once(':')
                .unwrap_or_default();
            let source = fake
                .files
                .iter()
                .find(|(file, _)| file.ends_with(path))
                .map_or_default(|(_, text)| text.clone());
            let text = at
                .parse::<usize>()
                .ok()
                .and_then(|at| source.lines().nth(at - 1))
                .unwrap_or_default();
            assert!(text.contains(&format!("fn {name}(")), "{head}: {text}");
            (head, name)
        })
        .collect()
}

/// A test with no doc, or only a block comment or a `doc` attribute, is one finding that says it has none.
///
/// Scenario: a recorded change plants a module of three tests: one with no
/// doc, one under a block comment, and one under a `doc` attribute.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - its findings are three `TEST-005`, one at each test's `fn`, each saying
///   that the test has no doc, so nothing states its scenario or what it
///   expects.
#[test]
fn a_test_with_no_doc_or_only_a_block_comment_or_a_doc_attribute_has_none() {
    let found = found_at_their_tests(include_str!("../cases/docstrings/no-doc.txt"));

    let at = "[TEST-005] tools/xtask/src/rules/planted/no_doc.rs";
    assert_eq!(
        found,
        [
            (format!("{at}:6"), "a_test_with_no_doc".to_owned()),
            (
                format!("{at}:12"),
                "a_test_under_a_block_comment".to_owned()
            ),
            (
                format!("{at}:18"),
                "a_test_under_a_doc_attribute".to_owned()
            ),
        ]
    );
    let (_, _, printed) = recorded(include_str!("../cases/docstrings/no-doc.txt"));
    assert!(printed.iter().all(|line| line.contains(
        "has no doc, so nothing states its scenario or what it expects. — fix: Write the doc in three parts"
    )));
}

/// Each part missing alone, and the labels out of order, are one finding each.
///
/// Scenario: a recorded change plants a module of seven tests, each doc short
/// of the form by one thing: an empty first line; no `Scenario:`; a
/// `Scenario:` with no empty line above it; a first line that opens with
/// `Scenario:`; no `Expected behavior:`; no item under it, its one line
/// opening with no `- `; and `Expected behavior:` above `Scenario:`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - its findings are seven `TEST-005`, one at each test's `fn`, in the
///   module's order;
/// - each names its one part missing, the two docs whose `Scenario:` opens
///   no paragraph and the first line that opens with it among them, or says
///   that the doc states `Expected behavior:` before `Scenario:`.
#[test]
fn each_part_missing_alone_and_the_labels_out_of_order_are_one_finding_each() {
    let case = include_str!("../cases/docstrings/parts.txt");

    let found = found_at_their_tests(case);

    let lines: Vec<&str> = found.iter().map(|(head, _)| head.as_str()).collect();
    let at = "[TEST-005] tools/xtask/src/rules/planted/parts.rs";
    assert_eq!(
        lines,
        [11, 20, 30, 39, 47, 58, 69].map(|line| format!("{at}:{line}"))
    );
    let (_, _, printed) = recorded(case);
    let said: Vec<&str> = printed
        .iter()
        .filter_map(|line| line.split_once("` ")?.1.split_once(" — fix: "))
        .map(|(what, _)| what)
        .collect();
    assert_eq!(
        said,
        [
            "holds no first line that says what the test holds.",
            "holds no paragraph that opens with `Scenario:`.",
            "holds no paragraph that opens with `Scenario:`.",
            "holds no paragraph that opens with `Scenario:`.",
            "holds no `Expected behavior:` list.",
            "holds no item under `Expected behavior:`.",
            "states `Expected behavior:` before `Scenario:`.",
        ]
    );
}

/// A doc missing several parts is one finding that names each.
///
/// Scenario: a recorded change plants a module of three tests: one whose doc
/// is its first line alone; one whose first line is empty and that holds no
/// label; and one whose first line is empty and whose `Expected behavior:`,
/// holding no item, stands above `Scenario:`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives one `TEST-005` finding for each test, at its `fn`;
/// - the first names two parts joined by "and", the second three as "no A,
///   no B and no C", and the third two parts and then the order, each
///   asserted whole.
#[test]
fn a_doc_missing_several_parts_is_one_finding_that_names_each() {
    let case = include_str!("../cases/docstrings/several.txt");

    let found = found_at_their_tests(case);

    let lines: Vec<&str> = found.iter().map(|(head, _)| head.as_str()).collect();
    let at = "[TEST-005] tools/xtask/src/rules/planted/several.rs";
    assert_eq!(lines, [7, 14, 23].map(|line| format!("{at}:{line}")));
    let (_, _, printed) = recorded(case);
    let said: Vec<&str> = printed
        .iter()
        .filter_map(|line| line.split_once(": The doc")?.1.split_once(" — fix: "))
        .map(|(what, _)| what)
        .collect();
    assert_eq!(
        said,
        [
            " of the test `a_test_with_a_first_line_alone` holds no paragraph that opens with `Scenario:` and no `Expected behavior:` list.",
            " of the test `a_test_with_no_part_of_the_form` holds no first line that says what the test holds, no paragraph that opens with `Scenario:` and no `Expected behavior:` list.",
            " of the test `a_test_with_two_parts_missing_and_its_labels_out_of_order` holds no first line that says what the test holds and no item under `Expected behavior:`, and states `Expected behavior:` before `Scenario:`.",
        ]
    );
}

/// A test in a `mod` with a body, or under a path that ends in `test`, is read, and a doc in the form around its attributes owes nothing.
///
/// Scenario: a recorded change plants a module of six tests: three with a doc
/// in the form, one above two attributes with a comment among them, one
/// between its attribute and `fn` with its item indented, and one split by
/// its attribute; and three with no doc, one under `#[tokio::test(…)]` over
/// three lines, one in a `#[cfg(test)]` module and one in a module inside it.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - its findings are three `TEST-005`, one for each test with no doc, at its
///   `fn`, and none for the docs in the form.
#[test]
fn a_test_in_a_mod_or_under_a_path_ending_in_test_is_read_and_its_doc_may_sit_around_its_attributes()
 {
    let found = found_at_their_tests(include_str!("../cases/docstrings/places.txt"));

    let at = "[TEST-005] tools/xtask/src/rules/planted/places.rs";
    assert_eq!(
        found,
        [
            (
                format!("{at}:43"),
                "a_test_under_a_path_that_ends_in_test".to_owned()
            ),
            (format!("{at}:50"), "a_test_in_a_mod_with_a_body".to_owned()),
            (format!("{at}:56"), "a_test_in_a_mod_inside_it".to_owned()),
        ]
    );
}

/// What is no test the rule sees owes nothing.
///
/// Scenario: a recorded change plants a module that holds a doc test, a
/// helper with a one-line doc, a test's text in a string and in a comment, a
/// test inside a function's body and one inside a `const` block, and a test
/// that a macro makes and one in a property test's block, none with a doc; the
/// real scan matched nothing in it.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_doc_test_a_helper_and_a_test_in_a_string_a_comment_a_body_a_const_block_or_a_macro_owe_nothing()
 {
    assert_eq!(
        replayed(include_str!("../cases/docstrings/owes-nothing.txt")),
        Vec::<String>::new()
    );
}

/// A test under a `cfg_attr` that gives `test`, up to three deep, is read, and a fourth or a `test` in the condition alone is none.
///
/// Scenario: a recorded change plants a module of five functions with no
/// doc: tests under one, two and three `cfg_attr` that give `test` after
/// their condition, a function under a fourth, and a function whose
/// `cfg_attr` holds `test` in its condition alone.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - its findings are three `TEST-005`, one at the `fn` of each test under
///   one, two and three `cfg_attr`, and none for the other two.
#[test]
fn a_test_under_a_cfg_attr_up_to_three_deep_is_read_and_a_fourth_or_its_condition_alone_is_none() {
    let found = found_at_their_tests(include_str!("../cases/docstrings/cfg-attr.txt"));

    let at = "[TEST-005] tools/xtask/src/rules/planted/cfg_attr.rs";
    assert_eq!(
        found,
        [
            (format!("{at}:10"), "a_test_under_one_cfg_attr".to_owned()),
            (format!("{at}:15"), "a_test_under_two_cfg_attr".to_owned()),
            (format!("{at}:20"), "a_test_under_three_cfg_attr".to_owned()),
        ]
    );
}

/// `TEST-005` is never a known finding.
///
/// Scenario: the recorded module of tests with no doc, and a `known.toml`
/// whose table of `TEST-005` lists the first of them by its key.
///
/// Expected behavior:
/// - no stage that judges the list is the producer of `TEST-005`;
/// - `verify --fast` exits 1;
/// - its first finding is the whole `[known]` fault at `known.toml:1`, which
///   says that `TEST-005` is a test whose docstring is missing or not in the
///   form and is never a known finding, with the fix to remove the table and
///   write each docstring;
/// - the three `TEST-005` findings are still reported, the listed one
///   among them.
#[test]
fn test_005_is_never_a_known_finding() {
    let (fake, args, printed) = recorded(include_str!("../cases/docstrings/no-doc.txt"));
    let fake = fake.with_file(
        "/r/known.toml",
        "[TEST-005]\n\"tools/xtask/src/rules/planted/no_doc.rs: fn a_test_with_no_doc() {\" = \"kept\"\n",
    );

    let run = run(&args, &fake);

    assert_eq!(producer_of("TEST-005"), None);
    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out.first().map(String::as_str),
        Some(
            "[known] known.toml:1: `TEST-005` is a test whose docstring is missing or not in the form, and a test's docstring is never a known finding. — fix: Remove the table, and write each test's docstring in the form that the finding's fix gives."
        )
    );
    assert_eq!(run.out.get(1..), Some(printed.as_slice()));
}

/// The recorded cases, each beside its name.
const CASES: [(&str, &str); 6] = [
    ("no-doc", include_str!("../cases/docstrings/no-doc.txt")),
    ("parts", include_str!("../cases/docstrings/parts.txt")),
    ("several", include_str!("../cases/docstrings/several.txt")),
    ("places", include_str!("../cases/docstrings/places.txt")),
    (
        "owes-nothing",
        include_str!("../cases/docstrings/owes-nothing.txt"),
    ),
    ("cfg-attr", include_str!("../cases/docstrings/cfg-attr.txt")),
];

/// Each case was recorded by the rules that the tree holds, so that a change to them is recorded again.
///
/// Scenario: the six recorded cases, each holding the file of rules by
/// which its real scan ran, beside that file as the tree holds it. What
/// varies is the case.
///
/// Expected behavior:
/// - each case's file of rules is the tree's, byte for byte.
#[test]
fn each_case_was_recorded_by_the_rules_that_the_tree_holds() {
    let rules = include_str!("../../../src/rules/docstring.yml");
    for (name, case) in CASES {
        let (fake, _, _) = recorded(case);
        let held = fake
            .files
            .iter()
            .find(|(file, _)| file.ends_with("src/rules/docstring.yml"))
            .map(|(_, text)| text.as_str());
        assert_eq!(held, Some(rules), "{name}");
    }
}

/// The rule reads a test by the text by which the facts of `known` read one.
///
/// Scenario: the file of rules by which ast-grep reads Rust's tests and their
/// docs for `TEST-005`, beside the rules by which `TEST-016` reads the facts
/// of tests; and the same file with a test's attribute read otherwise.
///
/// Expected behavior:
/// - the file holds the lines that find a test's attribute, as the facts'
///   rules do;
/// - each of its three lines that match an attribute is the facts' line;
/// - the file with another attribute does not hold them.
#[test]
fn the_rule_reads_a_test_by_the_text_by_which_the_facts_of_known_read_one() {
    let rules = include_str!("../../../src/rules/docstring.yml");
    let attribute = super::TEST_ATTRIBUTE.last().copied().unwrap_or_default();

    assert!(super::reads_a_test(rules) && super::reads_a_test(xtask::known::facts::RULES));
    let regexes: Vec<&str> = rules
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("regex: ^#"))
        .collect();
    assert_eq!(regexes, [attribute; 3]);
    assert!(!super::reads_a_test(&rules.replace(")*test(", ")*tests(")));
}

/// The rule reads every crate that the change affects, by its file of rules, once.
///
/// Scenario: the clean machine stands outside a git repository, so every crate
/// is affected, and its one crate is `xtask`.
///
/// Expected behavior:
/// - `verify --fast` exits 0;
/// - ast-grep was asked once for the tests' docstrings, by the whole command
///   line that names the file of rules and the folder `tools/xtask`.
#[test]
fn the_rule_reads_every_crate_the_change_affects_by_its_file_of_rules_once() {
    let fake = Fake::clean();

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(fake.lines("docstring.yml"), [SCAN]);
}

/// The rule reads each of the crates that a change affects, and no other.
///
/// Scenario: in git, a workspace of three crates, `munus-wire`, `munus-cli` and
/// the tool `xtask`, and a change against `main` that modifies a file of the
/// wire and a file of the command line, and nothing of the tool.
///
/// Expected behavior:
/// - `verify --fast` exits 0;
/// - ast-grep was asked once for the tests' docstrings, by the whole command
///   line that names the file of rules, then `crates/wire` and
///   `crates/cli/cli`, in the workspace's order, and not `tools/xtask`.
#[test]
fn the_rule_reads_each_of_the_crates_that_a_change_affects_and_no_other() {
    let package = |name: &str, folder: &str| {
        format!(
            r#"{{"name":"{name}","manifest_path":"/r/{folder}/Cargo.toml","dependencies":[],"targets":[{{"name":"lib","kind":["lib"]}}]}},"#
        )
    };
    let metadata = metadata("0.13.6").replacen(
        r#""packages":["#,
        &format!(
            r#""packages":[{}{}"#,
            package("munus-wire", "crates/wire"),
            package("munus-cli", "crates/cli/cli")
        ),
        1,
    );
    let mut fake = Fake::clean()
        .answering("cargo metadata", exits(0, &metadata))
        .in_git(
            "M\0crates/wire/src/lib.rs\0M\0crates/cli/cli/src/lib.rs\0",
            "",
        );
    for folder in ["crates/wire", "crates/cli/cli"] {
        fake = fake.with_file(
            &format!("/r/{folder}/Cargo.toml"),
            "[package]\nname = \"stand-in\"\n\n[lints]\nworkspace = true\n",
        );
    }

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines("docstring.yml"),
        [
            "ast-grep scan --config tools/xtask/src/rules/ast-grep/sgconfig.yml --no-ignore dot --no-ignore hidden --globs !.git --rule tools/xtask/src/rules/docstring.yml --json=stream crates/wire crates/cli/cli"
        ]
    );
}

/// A scan of the docstrings that cannot start is a tool failure, never a pass.
///
/// Scenario: on the clean machine, the program that the scan of the tests'
/// docstrings starts is not on `PATH`.
///
/// Expected behavior:
/// - `verify --fast` exits 2 and prints no finding;
/// - its one tool line says that `ast-grep` was not found, with how to
///   install its pinned version.
#[test]
fn a_scan_of_the_docstrings_that_cannot_start_is_a_tool_failure() {
    let fake = Fake::clean().answering(SCAN, Answer::Missing);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `ast-grep` failed: The program `ast-grep` was not found on `PATH`. — fix: Install it with `cargo install --locked ast-grep --version 0.51.3`."
        ]
    );
}
