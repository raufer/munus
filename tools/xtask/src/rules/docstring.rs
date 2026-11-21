// SPDX-License-Identifier: Apache-2.0
//! `TEST-005`: every test carries a docstring in the one form, so that a
//! reader of a failing test learns what it holds, the situation it sets up
//! and what it expects. The rule holds three parts, in their order: a first
//! line that is not empty; the label `Scenario:` opening a paragraph; and the
//! label `Expected behavior:` followed by at least one item. It gives one
//! finding for each test, at the test's line, naming every part missing, with
//! the doc's skeleton as the fix. It judges the form alone: the items'
//! punctuation, and whether each item is asserted, are review's.
//!
//! ast-grep, the tree's one reader of syntax, reads the tests and their docs
//! for it, inside the stage `ast-grep` and over the same crates; this module
//! judges what it read. ast-grep's own rules cannot hold it: a rule prints one
//! fixed message under an id that no other rule may share, so one finding that
//! names every missing part would be one rule for each set of parts.
//!
//! - **A test** is a function under an attribute whose path ends in `test`
//!   (`#[test]`, `#[tokio::test(…)]`), as `TEST-017` reads one, in the file
//!   itself or in a `mod` with a body, a `#[cfg(test)]` one among them. A
//!   function inside a function's body or a `const` block is none, since the
//!   harness does not collect it.
//! - **Its doc** is its `///` lines, above its attributes or between them and
//!   `fn`, other attributes and comments among them. A block comment or a
//!   `doc` attribute reads as no doc. Each line is read without its marker and
//!   the spaces after it.
//! - **`Scenario:`** opens a line whose line above is empty; **`Expected
//!   behavior:`** opens a line; **an item** is a later line that opens with
//!   `- `. A part may run over several lines.
//! - **Not seen:** a test that a macro makes (a property test's block, a table
//!   macro), which is no function to a reader of syntax; review holds it. A
//!   doc test is an example, and owes none.
//!
//! What a language gives the rule is a [`Language`]: how its tests and their
//! docs are read, and where its fix says a doc sits. The parts, their order
//! and the finding's words are every language's.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use crate::context::Context;
use crate::finding::{Finding, Outcome, relative};
use crate::stage::tool::Tool;
use crate::system::{Invocation, Parser, System};

/// The id of a test whose docstring is missing or not in the form.
pub const LINT: &str = "TEST-005";

/// The label that opens the scenario's paragraph.
const SCENARIO: &str = "Scenario:";

/// The label that opens the list of what the test expects.
const EXPECTED: &str = "Expected behavior:";

/// What opens each item of that list.
const ITEM: &str = "- ";

/// The fix's sentence that every language shares.
const FIX: &str = "Write the doc in three parts, in this order: a first line that says what the test holds, a paragraph that opens with `Scenario:`, and `Expected behavior:` followed by a list of what must come of it, each item on a line that opens with `- `.";

/// Holds what one language gives the rule.
#[derive(Clone, Copy, Debug)]
pub struct Language {
    /// The file of rules by which ast-grep reads the language's tests and
    /// their docs, under this crate's folder.
    pub rules: &'static str,
    /// Returns the tests that ast-grep printed by [`Language::rules`], from the
    /// root.
    pub read: fn(&str, &Path) -> Vec<Test>,
    /// The fix's sentence on where the language's doc sits.
    pub placed: &'static str,
}

/// Rust, read by the rules of `docstring.yml` beside this module.
pub const RUST: Language = Language {
    rules: "src/rules/docstring.yml",
    read: rust_tests,
    placed: "As `///` lines above the test: `/// <what the test holds>`, `///`, `/// Scenario: <what is set up>`, `///`, `/// Expected behavior:`, `/// - <an outcome>`.",
};

/// Holds one test as the rule reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Test {
    /// Its file, from the root.
    pub path: String,
    /// The line of its `fn`, counted from 1.
    pub line: u32,
    /// Its function's own name.
    pub name: String,
    /// Each line of its doc, in order, without its marker; none when it has
    /// no doc.
    pub doc: Vec<String>,
}

/// Names a part of the form that a doc lacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// A first line that is not empty.
    FirstLine,
    /// A paragraph that opens with `Scenario:`.
    Scenario,
    /// A line that opens with `Expected behavior:`.
    Expected,
    /// An item under `Expected behavior:`.
    Item,
}

impl Part {
    /// Returns what the doc holds no part of, as the finding words it.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::FirstLine => "no first line that says what the test holds",
            Self::Scenario => "no paragraph that opens with `Scenario:`",
            Self::Expected => "no `Expected behavior:` list",
            Self::Item => "no item under `Expected behavior:`",
        }
    }
}

/// Holds what a doc lacks of the form.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Judged {
    /// Each part missing, in the form's order.
    pub missing: Vec<Part>,
    /// Whether `Expected behavior:` comes before `Scenario:`.
    pub out_of_order: bool,
}

/// Returns what the doc of `lines`, each without its marker, lacks of the
/// form; a doc of no line lacks every part.
#[must_use]
pub fn judge(lines: &[String]) -> Judged {
    let lines: Vec<&str> = lines.iter().map(|line| line.trim_start()).collect();
    let scenario = lines
        .windows(2)
        .position(|pair| matches!(pair, [above, line] if above.trim().is_empty() && line.starts_with(SCENARIO)))
        .map(|above| above + 1);
    let expected = lines.iter().position(|line| line.starts_with(EXPECTED));
    let mut missing = Vec::new();
    if lines.first().is_none_or(|first| first.trim().is_empty()) {
        missing.push(Part::FirstLine);
    }
    if scenario.is_none() {
        missing.push(Part::Scenario);
    }
    match expected {
        None => missing.push(Part::Expected),
        Some(at) => {
            let later = lines.get(at + 1..).unwrap_or_default();
            if !later.iter().any(|line| line.starts_with(ITEM)) {
                missing.push(Part::Item);
            }
        }
    }
    Judged {
        missing,
        out_of_order: matches!((scenario, expected), (Some(scenario), Some(expected)) if expected < scenario),
    }
}

/// Returns what happened to the test named `name` whose doc is `lines`, as
/// the finding words it, or `None` when the doc is in the form.
#[must_use]
pub fn message(name: &str, lines: &[String]) -> Option<String> {
    if lines.is_empty() {
        return Some(format!(
            "The test `{name}` has no doc, so nothing states its scenario or what it expects."
        ));
    }
    let judged = judge(lines);
    let mut said = Vec::new();
    let words: Vec<&str> = judged.missing.iter().map(|part| part.words()).collect();
    match words.as_slice() {
        [] => {}
        [one] => said.push(format!("holds {one}")),
        [rest @ .., last] => said.push(format!("holds {} and {last}", rest.join(", "))),
    }
    if judged.out_of_order {
        said.push(format!("states `{EXPECTED}` before `{SCENARIO}`"));
    }
    (!said.is_empty()).then(|| format!("The doc of the test `{name}` {}.", said.join(", and ")))
}

/// Returns the finding for `test` in `language`, or `None` when its doc is in
/// the form.
#[must_use]
pub fn finding(test: &Test, language: &Language) -> Option<Finding> {
    let what = message(&test.name, &test.doc)?;
    Some(Finding::new(
        LINT,
        &test.path,
        test.line,
        &what,
        &format!("{FIX} {}", language.placed),
    ))
}

/// Returns the findings of the rule over `folders`, each from the root, as
/// `tool` reads them in `language`.
#[must_use]
pub fn judged(
    tool: &Tool,
    system: &dyn System,
    context: &Context,
    language: &Language,
    folders: &[String],
) -> Outcome {
    let rules = format!("{}/{}", context.home, language.rules);
    let mut args = vec!["--rule", rules.as_str(), "--json=stream"];
    args.extend(folders.iter().map(String::as_str));
    let scan = Invocation::parser(Parser::Scan, &context.home, &args, &context.root);
    match tool.launch(system, &scan) {
        Ok(output) => {
            let findings = (language.read)(&output.stdout, &context.root)
                .iter()
                .filter_map(|test| finding(test, language))
                .collect();
            tool.judge(&scan, &output, findings)
        }
        Err(failed) => failed,
    }
}

/// Returns the Rust tests that ast-grep printed by [`RUST`]'s rules, each with
/// its doc: a doc's line belongs to the first test after it in its file.
#[must_use]
pub fn rust_tests(stdout: &str, root: &Path) -> Vec<Test> {
    let mut tests: BTreeMap<(String, u64), Test> = BTreeMap::new();
    let mut lines: Vec<(String, u64, String)> = Vec::new();
    for found in stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
    {
        let field = |at: &str| found.pointer(at).and_then(Value::as_str);
        let (Some(rule), Some(file), Some(start)) = (
            field("/ruleId"),
            field("/file"),
            found
                .pointer("/range/byteOffset/start")
                .and_then(Value::as_u64),
        ) else {
            continue;
        };
        let path = relative(file, root);
        match rule {
            "docstring-test" => {
                let line = found
                    .pointer("/range/start/line")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let test = Test {
                    path: path.clone(),
                    // ast-grep counts lines from 0.
                    line: u32::try_from(line + 1).unwrap_or(u32::MAX),
                    name: field("/metaVariables/single/NAME/text")
                        .unwrap_or_default()
                        .to_owned(),
                    doc: Vec::new(),
                };
                tests.insert((path, start), test);
            }
            "docstring-line" => {
                let line = field("/text").unwrap_or_default().trim_end();
                let line = line.strip_prefix("///").unwrap_or(line);
                lines.push((path, start, line.to_owned()));
            }
            _ => {}
        }
    }
    lines.sort();
    for (path, start, line) in lines {
        let owner = tests
            .range((path.clone(), start)..)
            .next()
            .filter(|((file, _), _)| *file == path)
            .map(|(key, _)| key.clone());
        if let Some(test) = owner.and_then(|key| tests.get_mut(&key)) {
            test.doc.push(line);
        }
    }
    let mut found: Vec<Test> = tests.into_values().collect();
    found.sort_by(|one, other| (&one.path, one.line).cmp(&(&other.path, other.line)));
    found
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{RUST, Test, finding, message, rust_tests};

    /// Each doc gives the words of what it lacks, every part named once.
    ///
    /// Scenario: a table of docs of a test named `t`, each beside what the
    /// finding says of it: the form whole, with a part over two lines; the
    /// form with an indented item; each part missing alone, a first line of
    /// spaces among them; the labels out of order; two and three parts
    /// missing; two missing with the labels out of order; a `Scenario:` with
    /// no empty line above it; a first line that opens with `Scenario:`; each
    /// label written inside a sentence and opening no line; and a line that
    /// opens with `- ` above `Expected behavior:`, none below it. What varies
    /// is the doc.
    ///
    /// Expected behavior:
    /// - each doc gives the words beside it, and the docs in the form give
    ///   none.
    #[test]
    fn each_doc_gives_the_words_of_what_it_lacks_every_part_named_once() {
        let cases = [
            (
                "A.\n\nScenario: x\nover two.\n\nExpected behavior:\n- y;\n  z.",
                None,
            ),
            ("A.\n\nScenario: x.\n\nExpected behavior:\n  - y.", None),
            (
                "  \n\nScenario: x.\n\nExpected behavior:\n- y.",
                Some("holds no first line that says what the test holds."),
            ),
            (
                "A.\n\nExpected behavior:\n- y.",
                Some("holds no paragraph that opens with `Scenario:`."),
            ),
            (
                "A.\n\nScenario: x.",
                Some("holds no `Expected behavior:` list."),
            ),
            (
                "A.\n\nScenario: x.\n\nExpected behavior:\nnone.",
                Some("holds no item under `Expected behavior:`."),
            ),
            (
                "A.\n\nExpected behavior:\n- y.\n\nScenario: x.",
                Some("states `Expected behavior:` before `Scenario:`."),
            ),
            (
                "A.",
                Some(
                    "holds no paragraph that opens with `Scenario:` and no `Expected behavior:` list.",
                ),
            ),
            (
                "",
                Some(
                    "holds no first line that says what the test holds, no paragraph that opens with `Scenario:` and no `Expected behavior:` list.",
                ),
            ),
            (
                "\nExpected behavior:\n\nScenario: x.",
                Some(
                    "holds no first line that says what the test holds and no item under `Expected behavior:`, and states `Expected behavior:` before `Scenario:`.",
                ),
            ),
            (
                "A.\nScenario: x.\n\nExpected behavior:\n- y.",
                Some("holds no paragraph that opens with `Scenario:`."),
            ),
            (
                "Scenario: x.\n\nExpected behavior:\n- y.",
                Some("holds no paragraph that opens with `Scenario:`."),
            ),
            (
                "A.\n\nIt names Scenario: inside a sentence.\n\nExpected behavior:\n- y.",
                Some("holds no paragraph that opens with `Scenario:`."),
            ),
            (
                "A.\n\nScenario: x.\n\nIt names Expected behavior: inside a sentence.\n- y.",
                Some("holds no `Expected behavior:` list."),
            ),
            (
                "A.\n\nScenario: x.\n- an item above the label.\n\nExpected behavior:\nnone.",
                Some("holds no item under `Expected behavior:`."),
            ),
        ];
        for (text, expected) in cases {
            let lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
            let expected = expected.map(|said| format!("The doc of the test `t` {said}"));
            assert_eq!(message("t", &lines), expected, "{text:?}");
        }
    }

    /// A test with no doc is the finding that says so, with the skeleton as
    /// its fix.
    ///
    /// Scenario: a Rust test `t` at line 9 of `a/src/lib.rs` whose doc holds
    /// no line.
    ///
    /// Expected behavior:
    /// - its finding is the whole `TEST-005` finding at `a/src/lib.rs:9`, which
    ///   says the test has no doc, with the fix to write the doc in three
    ///   parts as `///` lines above the test.
    #[test]
    fn a_test_with_no_doc_is_the_finding_that_says_so_with_the_skeleton_as_its_fix() {
        let test = Test {
            path: "a/src/lib.rs".to_owned(),
            line: 9,
            name: "t".to_owned(),
            doc: Vec::new(),
        };

        assert_eq!(
            finding(&test, &RUST)
                .map(|found| found.to_string())
                .as_deref(),
            Some(
                "[TEST-005] a/src/lib.rs:9: The test `t` has no doc, so nothing states its scenario or what it expects. — fix: Write the doc in three parts, in this order: a first line that says what the test holds, a paragraph that opens with `Scenario:`, and `Expected behavior:` followed by a list of what must come of it, each item on a line that opens with `- `. As `///` lines above the test: `/// <what the test holds>`, `///`, `/// Scenario: <what is set up>`, `///`, `/// Expected behavior:`, `/// - <an outcome>`."
            )
        );
    }

    /// Each doc line belongs to the first test after it in its file, without
    /// its marker.
    ///
    /// Scenario: what ast-grep printed by the rules of Rust, cut to the fields
    /// that are read: in `/r/a/src/lib.rs`, a doc line at byte 0, a test `one`
    /// at byte 40 on line 2, counted from 0, a doc line at byte 60 written with
    /// no space after its marker, and a test `two` at byte 90 on line 6; in
    /// `/r/a/src/b.rs`, a test `bare` at byte 10 on line 0; a match of another
    /// rule; and a line that is not JSON.
    ///
    /// Expected behavior:
    /// - the tests are, in order, `bare` of `a/src/b.rs` at line 1 with no
    ///   doc, `one` of `a/src/lib.rs` at line 3 with its line ` A.`, the
    ///   space after the marker kept for the judge, and `two` at line 7 with
    ///   its line `B.`.
    #[test]
    fn each_doc_line_belongs_to_the_first_test_after_it_without_its_marker() {
        let printed = concat!(
            r#"{"text":"/// A.\n","range":{"byteOffset":{"start":0}},"file":"/r/a/src/lib.rs","ruleId":"docstring-line"}"#,
            "\n",
            r#"{"range":{"byteOffset":{"start":40},"start":{"line":2}},"file":"/r/a/src/lib.rs","ruleId":"docstring-test","metaVariables":{"single":{"NAME":{"text":"one"}}}}"#,
            "\n",
            r#"{"text":"///B.\n","range":{"byteOffset":{"start":60}},"file":"/r/a/src/lib.rs","ruleId":"docstring-line"}"#,
            "\n",
            r#"{"range":{"byteOffset":{"start":90},"start":{"line":6}},"file":"/r/a/src/lib.rs","ruleId":"docstring-test","metaVariables":{"single":{"NAME":{"text":"two"}}}}"#,
            "\n",
            r#"{"range":{"byteOffset":{"start":10},"start":{"line":0}},"file":"/r/a/src/b.rs","ruleId":"docstring-test","metaVariables":{"single":{"NAME":{"text":"bare"}}}}"#,
            "\n",
            r#"{"range":{"byteOffset":{"start":5}},"file":"/r/a/src/b.rs","ruleId":"PORT-001"}"#,
            "\nnot a match\n",
        );

        let found: Vec<(String, u32, String, Vec<String>)> = rust_tests(printed, Path::new("/r"))
            .into_iter()
            .map(|test| (test.path, test.line, test.name, test.doc))
            .collect();

        assert_eq!(
            found,
            [
                ("a/src/b.rs".to_owned(), 1, "bare".to_owned(), Vec::new()),
                (
                    "a/src/lib.rs".to_owned(),
                    3,
                    "one".to_owned(),
                    vec![" A.".to_owned()]
                ),
                (
                    "a/src/lib.rs".to_owned(),
                    7,
                    "two".to_owned(),
                    vec!["B.".to_owned()]
                ),
            ]
        );
    }
}
