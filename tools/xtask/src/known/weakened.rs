// SPDX-License-Identifier: Apache-2.0
//! `TEST-016`: a test that the change removes, marks to be skipped, or
//! loosens is a finding, unless a commit of the branch carries a
//! `Test-Change` trailer that names that test.
//!
//! Every changed Rust file is read, and every changed Python file that pytest
//! would collect (`test_*.py`, `*_test.py`), each in the base and in the
//! change, through [`facts`]. A test is matched by its name in its file. One
//! that the base holds and the change does not is removed: a test moved to
//! another file or renamed is a removal there and an addition elsewhere.
//! Loosened is what a machine can see of it: fewer oracles in a test that
//! remains.
//!
//! A trailer names a test when its value's first word is the test's path,
//! `::`, and its name in the file, such as
//! `tools/xtask/src/finding.rs::tests::a_finding_exits_one`; the reason
//! follows.

use std::collections::BTreeMap;
use std::path::Path;

use crate::context::{Changed, Context};
use crate::finding::{Finding, Outcome, relative};
use crate::known::branch::{TEST_CHANGE, Trailer, at_base};
use crate::known::facts::{self, Test};
use crate::stage::tool::Tool;
use crate::system::{Invocation, System};

/// The id of a test removed, skipped or loosened without its trailer.
pub const LINT: &str = "TEST-016";

/// The folder under the target directory where the base's copies are kept,
/// for ast-grep to read.
pub const BASE_COPIES: &str = "xtask/known/base";

/// Returns whether a file at `path` holds tests that `TEST-016` reads.
#[must_use]
pub fn holds_tests(path: &str) -> bool {
    let file = Path::new(path);
    let stem = file
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    match file.extension().and_then(|extension| extension.to_str()) {
        Some("rs") => true,
        Some("py") => stem.starts_with("test_") || stem.ends_with("_test"),
        Some(_) | None => false,
    }
}

/// Names how a test promises less in the change than in the base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Weakening {
    /// The base holds it and the change does not.
    Removed,
    /// The change marks it to be skipped.
    Skipped,
    /// It holds fewer oracles.
    Loosened {
        /// The base's count.
        before: usize,
        /// The change's count.
        after: usize,
    },
}

/// Holds one test that promises less, and how.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Weakened {
    /// The test's name in its file.
    pub test: String,
    /// Its line in the change; 1 when it is removed.
    pub line: u32,
    /// How it promises less.
    pub how: Weakening,
}

/// Returns each test of `base` that promises less in `head`, in the base's
/// order. Two tests of one name in a file are matched in their order.
#[must_use]
pub fn compare(base: &[Test], head: &[Test]) -> Vec<Weakened> {
    let mut by_name: BTreeMap<&str, Vec<&Test>> = BTreeMap::new();
    for test in head.iter().rev() {
        by_name.entry(&test.name).or_default().push(test);
    }
    let mut found = Vec::new();
    for was in base {
        let Some(now) = by_name.get_mut(was.name.as_str()).and_then(Vec::pop) else {
            found.push(weakened(was, 1, Weakening::Removed));
            continue;
        };
        if now.skipped && !was.skipped {
            found.push(weakened(now, now.line, Weakening::Skipped));
        }
        if now.oracles < was.oracles {
            let how = Weakening::Loosened {
                before: was.oracles,
                after: now.oracles,
            };
            found.push(weakened(now, now.line, how));
        }
    }
    found
}

fn weakened(test: &Test, line: u32, how: Weakening) -> Weakened {
    Weakened {
        test: test.name.clone(),
        line,
        how,
    }
}

/// Returns the finding for each test of the file at `path` that promises
/// less and that no `Test-Change` trailer names.
#[must_use]
pub fn findings(path: &str, weakened: &[Weakened], trailers: &[Trailer]) -> Vec<Finding> {
    weakened
        .iter()
        .filter(|weakened| !named(&format!("{path}::{}", weakened.test), trailers))
        .map(|weakened| {
            let test = &weakened.test;
            let what = match weakened.how {
                Weakening::Removed => {
                    format!("The change removes the test `{test}`, which the base holds")
                }
                Weakening::Skipped => {
                    format!("The change marks the test `{test}` to be skipped, so it may not run")
                }
                Weakening::Loosened { before, after } => format!(
                    "The test `{test}` holds {after} oracle(s) where the base holds {before}"
                ),
            };
            Finding::new(
                LINT,
                path,
                weakened.line,
                &format!("{what}, and no commit of the branch carries a `{TEST_CHANGE}` trailer that names it."),
                &format!(
                    "Keep the test and change the code, or add the trailer `{TEST_CHANGE}: {path}::{test} <reason>` to a commit of the branch."
                ),
            )
        })
        .collect()
}

/// Returns whether a `Test-Change` trailer names the test `id`.
#[must_use]
pub fn named(id: &str, trailers: &[Trailer]) -> bool {
    trailers.iter().any(|trailer| {
        trailer.is(TEST_CHANGE) && trailer.value.split_whitespace().next() == Some(id)
    })
}

/// Reads the tests of each changed file that holds tests, in the base at
/// `from` and in the change, and returns what `TEST-016` finds.
#[must_use]
pub fn judge(
    context: &Context,
    system: &dyn System,
    from: Option<&str>,
    changed: &[&Changed],
    trailers: &[Trailer],
) -> Outcome {
    let paths: Vec<&str> = changed
        .iter()
        .map(|changed| changed.path.as_str())
        .collect();
    let base = match from {
        Some(from) => match at_base(system, &context.root, from, &paths) {
            Ok(base) => base,
            Err(failed) => return Outcome::failed(failed),
        },
        None => Vec::new(),
    };
    if base.is_empty() {
        return Outcome::default();
    }
    let copies = context.target.join(BASE_COPIES);
    let mut args = match written(context, system, &base) {
        Ok(written) => written,
        Err(failed) => return failed,
    };
    args.extend(
        changed
            .iter()
            .filter(|changed| !changed.deleted)
            .map(|changed| changed.path.clone()),
    );
    let read = match scan(context, system, &args) {
        Ok(read) => read,
        Err(failed) => return failed,
    };
    let mut found = Vec::new();
    for (path, _) in &base {
        let side = |file: &Path| read.get(&file.to_string_lossy().into_owned()).cloned();
        let was = side(&copies.join(path)).unwrap_or_default();
        let now = side(Path::new(path)).unwrap_or_default();
        found.extend(findings(path, &compare(&was, &now), trailers));
    }
    Outcome::found(found)
}

/// Writes the base's copy of each `(path, text)` under [`BASE_COPIES`], and
/// returns where each was written, in order.
///
/// # Errors
///
/// Returns the failure of `xtask` when a copy cannot be written.
pub fn written(
    context: &Context,
    system: &dyn System,
    base: &[(String, String)],
) -> Result<Vec<String>, Outcome> {
    let copies = context.target.join(BASE_COPIES);
    let mut written = Vec::new();
    for (path, text) in base {
        let copy = copies.join(path);
        if let Err(why) = system.write(&copy, text) {
            return Err(Outcome::failed(crate::finding::ToolFailure::new(
                "xtask",
                &format!("The base's copy of `{path}` cannot be written: {why}"),
                &format!(
                    "Make `{}` writable, and run `cargo xtask verify` again.",
                    copies.display()
                ),
            )));
        }
        written.push(copy.to_string_lossy().into_owned());
    }
    Ok(written)
}

/// Runs ast-grep with the rules of the facts over `files`, and returns the
/// tests of each, by the path it was given ([`given`]).
fn scan(
    context: &Context,
    system: &dyn System,
    files: &[String],
) -> Result<BTreeMap<String, Vec<Test>>, Outcome> {
    let stdout = scanned(context, system, facts::RULES, files)?;
    Ok(facts::tests(&stdout)
        .into_iter()
        .map(|(file, tests)| (given(file, files, context), tests))
        .collect())
}

/// Runs ast-grep with the inline `rules` over `files`, and returns what it
/// printed, one match a line as JSON.
///
/// # Errors
///
/// Returns the failure of ast-grep when it cannot run or fails.
pub fn scanned(
    context: &Context,
    system: &dyn System,
    rules: &str,
    files: &[String],
) -> Result<String, Outcome> {
    let version = context.pin("ast-grep").unwrap_or("its pinned version");
    let tool = Tool::new(
        "ast-grep",
        &format!("Install it with `cargo install --locked ast-grep --version {version}`."),
    );
    let mut args = vec!["scan", "--inline-rules", rules, "--json=stream"];
    args.extend(files.iter().map(String::as_str));
    let invocation = Invocation::new("ast-grep", &args, &context.root);
    let output = tool.launch(system, &invocation)?;
    let judged = tool.judge(&invocation, &output, Vec::new());
    if !judged.failures.is_empty() {
        return Err(judged);
    }
    Ok(output.stdout)
}

/// Returns a file as ast-grep printed it, by the path it was given in
/// `files`: made relative to the root when it printed it absolute.
#[must_use]
pub fn given(file: String, files: &[String], context: &Context) -> String {
    if files.contains(&file) {
        file
    } else {
        relative(&file, &context.root)
    }
}

#[cfg(test)]
mod tests {
    use super::{Weakened, Weakening, compare, findings, holds_tests};
    use crate::known::branch::Trailer;
    use crate::known::facts::Test;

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

    /// The files read for weakened tests are every Rust file and the Python
    /// files that pytest collects.
    ///
    /// Scenario: six paths: a Rust file of the tool; a model's test file named
    /// `test_*.py`, and one named `*_test.py`; a `conftest.py`; a file whose
    /// name only begins as a Python file; and a Python file in a folder whose
    /// name begins with `test_`.
    ///
    /// Expected behavior:
    /// - the Rust file and the two test files are read;
    /// - the `conftest.py`, the file whose name only begins as a Python file,
    ///   and the file in the folder named `test_` are not.
    #[test]
    fn the_files_read_are_every_rust_file_and_the_python_files_pytest_collects() {
        assert!(holds_tests("tools/xtask/src/finding.rs"));
        assert!(holds_tests("models/reference/tests/test_judged.py"));
        assert!(holds_tests("models/a/tests/judged_test.py"));
        assert!(!holds_tests("models/reference/tests/conftest.py"));
        assert!(!holds_tests("models/reference/kernel/test.py.txt"));
        assert!(!holds_tests("models/test_dir/kernel.py"));
    }

    /// A test that the change removes, skips or makes assert less is found, and
    /// one it keeps is not.
    ///
    /// Scenario: the tests of a file at the base and in the change: `kept`,
    /// unchanged; `gone`, removed; `ignored`, skipped in the change, at line 8;
    /// `looser`, down from three assertions to one, at line 14; `was_skipped`,
    /// skipped at both and down from one assertion to none, at line 22; and
    /// `added`, skipped and new in the change.
    ///
    /// Expected behavior:
    /// - the weakened tests are, in order: `gone`, removed, at line 1;
    ///   `ignored`, skipped, at line 8; `looser`, loosened from 3 to 1, at line
    ///   14; and `was_skipped`, loosened from 1 to 0, at line 22;
    /// - `kept` and `added` are not found.
    #[test]
    fn a_test_removed_skipped_or_asserting_less_is_found_and_one_kept_is_not() {
        let base = [
            test("tests::kept", 3, 2),
            test("tests::gone", 9, 1),
            test("tests::ignored", 12, 1),
            test("tests::looser", 20, 3),
            skipped("tests::was_skipped", 30, 1),
        ];
        let head = [
            test("tests::kept", 3, 2),
            skipped("tests::ignored", 8, 1),
            test("tests::looser", 14, 1),
            skipped("tests::was_skipped", 22, 0),
            skipped("tests::added", 40, 0),
        ];

        assert_eq!(
            compare(&base, &head),
            [
                Weakened {
                    test: "tests::gone".to_owned(),
                    line: 1,
                    how: Weakening::Removed
                },
                Weakened {
                    test: "tests::ignored".to_owned(),
                    line: 8,
                    how: Weakening::Skipped
                },
                Weakened {
                    test: "tests::looser".to_owned(),
                    line: 14,
                    how: Weakening::Loosened {
                        before: 3,
                        after: 1
                    }
                },
                Weakened {
                    test: "tests::was_skipped".to_owned(),
                    line: 22,
                    how: Weakening::Loosened {
                        before: 1,
                        after: 0
                    }
                },
            ]
        );
    }

    /// Two tests of one name are matched in their order, and the one that is
    /// gone is found.
    ///
    /// Scenario: a file whose base holds two tests named `works`, at lines 3
    /// and 9, and whose change holds one, at line 3.
    ///
    /// Expected behavior:
    /// - one test is found;
    /// - it is found as removed.
    #[test]
    fn two_tests_of_one_name_are_matched_in_order_and_the_second_gone_is_found() {
        let base = [test("works", 3, 1), test("works", 9, 1)];
        let head = [test("works", 3, 1)];

        let found = compare(&base, &head);

        assert_eq!(found.len(), 1);
        assert_eq!(
            found.first().map(|found| &found.how),
            Some(&Weakening::Removed)
        );
    }

    /// A `Test-Change` trailer names one test by its first word, and admits
    /// that test alone.
    ///
    /// Scenario: two tests of `a.rs` removed, `tests::gone` and
    /// `tests::gone_too`, whose id begins with the other's; once with a trailer
    /// that names `a.rs::tests::gone` and gives a reason, and once with one
    /// that names `a.rs::tests::gone_too`.
    ///
    /// Expected behavior:
    /// - with the trailer of `gone`, the one finding is the whole
    ///   ``[TEST-016] a.rs:1: The change removes the test `tests::gone_too`, which the base holds, and no commit of the branch carries a `Test-Change` trailer that names it. — fix: Keep the test and change the code, or add the trailer `Test-Change: a.rs::tests::gone_too <reason>` to a commit of the branch.``;
    /// - with the trailer of `gone_too`, the one finding names `tests::gone`.
    #[test]
    fn a_trailer_names_one_test_by_its_first_word_and_admits_it_alone() {
        let weakened = [
            Weakened {
                test: "tests::gone".to_owned(),
                line: 1,
                how: Weakening::Removed,
            },
            Weakened {
                test: "tests::gone_too".to_owned(),
                line: 1,
                how: Weakening::Removed,
            },
        ];
        let named = |value: &str| {
            let trailers = [Trailer {
                key: "Test-Change".to_owned(),
                value: value.to_owned(),
            }];
            findings("a.rs", &weakened, &trailers)
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<String>>()
        };

        assert_eq!(
            named("a.rs::tests::gone folded into `tests::kept`"),
            [
                "[TEST-016] a.rs:1: The change removes the test `tests::gone_too`, which the base holds, and no commit of the branch carries a `Test-Change` trailer that names it. — fix: Keep the test and change the code, or add the trailer `Test-Change: a.rs::tests::gone_too <reason>` to a commit of the branch."
            ]
        );
        // A trailer that names `gone_too` does not name `gone`, whose id is a
        // prefix of it.
        assert_eq!(
            named("a.rs::tests::gone_too folded into `tests::kept`")
                .iter()
                .map(|line| line.contains("`tests::gone`"))
                .collect::<Vec<bool>>(),
            [true]
        );
    }
}
