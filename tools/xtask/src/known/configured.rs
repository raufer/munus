// SPDX-License-Identifier: Apache-2.0
//! `TEST-016` for a test that pytest's configuration leaves out: an option of
//! a `pyproject.toml` that deselects, ignores or filters tests, and a
//! `conftest.py` that skips or deselects one. Each is a finding unless a
//! commit of the branch carries a `Test-Change` trailer that names it, as
//! `<path>::<name>`.
//!
//! - **An option** is read in `[tool.pytest.ini_options]` and in
//!   `[tool.pytest]`. A word of `addopts` among [`LEAVING`] that the change
//!   adds is named `addopts`; a change to an option of [`CHOOSING`] is named
//!   by the option.
//! - **A conftest** is read through ast-grep, as the tests are ([`conftest`]): a
//!   hook that can leave a test out, an assignment of `collect_ignore`,
//!   `collect_ignore_glob`, `pytestmark` or `pytest_plugins`, and a call that
//!   skips, marks or deselects. Each is named by the function at the module's
//!   top level that holds it, else by itself; a name that the change holds
//!   more often than the base is a finding.

pub mod conftest;

use std::collections::BTreeMap;
use std::path::Path;

use toml::de::{DeTable, DeValue};

use crate::context::{Changed, Context};
use crate::finding::{Finding, Outcome};
use crate::known::branch::{self, Spelling, TEST_CHANGE, Trailer, at_base};
use crate::known::weakened::LINT;
use crate::map::table::{line_of, quoted};
use crate::system::System;

/// The options whose change chooses which tests pytest collects or runs.
pub const CHOOSING: [&str; 6] = [
    "testpaths",
    "python_files",
    "python_classes",
    "python_functions",
    "norecursedirs",
    "usefixtures",
];

/// The words of `addopts` that leave a test out of a run: they choose tests
/// by name or mark, deselect or ignore them, collect without running, load
/// another plugin or configuration, or skip the conftests.
pub const LEAVING: [&str; 19] = [
    "-k",
    "-m",
    "--deselect",
    "--ignore",
    "--ignore-glob",
    "-p",
    "--lf",
    "--last-failed",
    "--sw",
    "--stepwise",
    "--stepwise-skip",
    "--co",
    "--collect-only",
    "--noconftest",
    "-c",
    "--config-file",
    "--confcutdir",
    "--rootdir",
    "--override-ini",
];

/// Returns whether a change to this path concerns the rule: a project's
/// `pyproject.toml` or a `conftest.py`.
#[must_use]
pub fn watched(path: &str) -> bool {
    let name = Path::new(path).file_name().and_then(|name| name.to_str());
    matches!(name, Some("pyproject.toml" | "conftest.py"))
}

/// Reads each changed file that configures pytest, in the base at `from` and
/// in the change, and returns what `TEST-016` finds.
#[must_use]
pub fn judge(
    context: &Context,
    system: &dyn System,
    from: &str,
    changed: &[&Changed],
    trailers: &[Trailer],
) -> Outcome {
    let paths: Vec<&str> = changed
        .iter()
        .filter(|changed| !changed.deleted)
        .map(|changed| changed.path.as_str())
        .collect();
    let base: BTreeMap<String, String> = match at_base(system, &context.root, from, &paths) {
        Ok(base) => base.into_iter().collect(),
        Err(failed) => return Outcome::failed(failed),
    };
    let mut found = Vec::new();
    for path in paths.iter().filter(|path| path.ends_with("pyproject.toml")) {
        let now = system.read(&context.root.join(path)).unwrap_or_default();
        let was = base.get(*path).map_or("", String::as_str);
        found.extend(options(path, was, &now));
    }
    let conftests: Vec<&str> = paths
        .iter()
        .copied()
        .filter(|path| path.ends_with("conftest.py"))
        .collect();
    if !conftests.is_empty() {
        match conftest::findings(context, system, &conftests, &base) {
            Ok(more) => found.extend(more),
            Err(failed) => return failed,
        }
    }
    Outcome::found(
        found
            .into_iter()
            .filter_map(|(path, name, line, what)| {
                let id = format!("{path}::{name}");
                let named = branch::named(trailers, TEST_CHANGE, &id, Spelling::Flat);
                let unanswered = branch::unanswered(named, TEST_CHANGE)?;
                Some(Finding::new(
                    LINT,
                    &path,
                    line,
                    &format!("{what}, and {unanswered}"),
                    &format!(
                        "Keep every test in the run, or add the trailer `{TEST_CHANGE}: {id} <reason>` to a commit of the branch"
                    ),
                ))
            })
            .collect(),
    )
}

/// One thing that leaves a test out: its file, its name, its line in the
/// change, and what it does, as the start of a sentence.
pub type Left = (String, String, u32, String);

/// Returns what the change to a `pyproject.toml` adds that leaves a test out,
/// from its text at the base, `was`, and in the change, `now`.
#[must_use]
pub fn options(path: &str, was: &str, now: &str) -> Vec<Left> {
    let before = read_options(was);
    let after = read_options(now);
    let mut found = Vec::new();
    let words = |options: &[(String, String, usize)]| -> Vec<String> {
        options
            .iter()
            .filter(|(key, _, _)| key == "addopts")
            .flat_map(|(_, value, _)| leaving(value))
            .collect()
    };
    let (had, has) = (words(&before), words(&after));
    let added: Vec<String> = LEAVING
        .iter()
        .filter(|option| {
            let count = |words: &[String]| words.iter().filter(|word| word == *option).count();
            count(&has) > count(&had)
        })
        .map(|option| (*option).to_owned())
        .collect();
    if !added.is_empty() {
        let line = at(now, &after, "addopts");
        found.push((
            path.to_owned(),
            "addopts".to_owned(),
            line,
            format!(
                "The change adds {} to pytest's `addopts`, which leaves tests out of the run",
                quoted(&added)
            ),
        ));
    }
    for key in CHOOSING {
        let value = |options: &[(String, String, usize)]| {
            options
                .iter()
                .find(|(name, _, _)| name == key)
                .map(|(_, value, _)| value.clone())
        };
        if value(&before) != value(&after) {
            found.push((
                path.to_owned(),
                key.to_owned(),
                at(now, &after, key),
                format!("The change sets pytest's `{key}` anew, which chooses the tests that run"),
            ));
        }
    }
    found
}

/// The line of `key` among `options` read from `text`; 1 when it is gone.
fn at(text: &str, options: &[(String, String, usize)], key: &str) -> u32 {
    options
        .iter()
        .find(|(name, _, _)| name == key)
        .map_or(1, |(_, _, start)| line_of(text, *start))
}

/// Returns each option of pytest that `text` holds, in `[tool.pytest]` and
/// `[tool.pytest.ini_options]`, as its key, its value as text and the byte
/// where the key starts. Text that is not TOML holds none.
fn read_options(text: &str) -> Vec<(String, String, usize)> {
    let Ok(document) = DeTable::parse(text) else {
        return Vec::new();
    };
    let Some(pytest) =
        table(document.get_ref().get("tool")).and_then(|tool| table(tool.get("pytest")))
    else {
        return Vec::new();
    };
    let mut options = Vec::new();
    let mut read = |entries: &DeTable<'_>| {
        for (key, value) in entries {
            if key.get_ref() != "ini_options" {
                options.push((
                    key.get_ref().to_string(),
                    shown(value.get_ref()),
                    key.span().start,
                ));
            }
        }
    };
    read(pytest);
    if let Some(ini) = table(pytest.get("ini_options")) {
        read(ini);
    }
    options
}

/// The table that `value` holds, if it is one.
#[must_use]
pub fn table<'a, 'i>(value: Option<&'a toml::Spanned<DeValue<'i>>>) -> Option<&'a DeTable<'i>> {
    match value.map(toml::Spanned::get_ref) {
        Some(DeValue::Table(table)) => Some(table),
        Some(_) | None => None,
    }
}

/// A value of an option as text: a string as it is, a list as its items
/// joined with spaces.
fn shown(value: &DeValue<'_>) -> String {
    match value {
        DeValue::String(text) => text.to_string(),
        DeValue::Array(items) => items
            .iter()
            .map(|item| shown(item.get_ref()))
            .collect::<Vec<String>>()
            .join(" "),
        other @ (DeValue::Integer(_)
        | DeValue::Float(_)
        | DeValue::Boolean(_)
        | DeValue::Datetime(_)
        | DeValue::Table(_)) => format!("{other:?}"),
    }
}

/// The words of an `addopts` value that are among [`LEAVING`], each as the
/// option it is: `--deselect=x` and `-kslow` are `--deselect` and `-k`.
fn leaving(value: &str) -> Vec<String> {
    value
        .split_whitespace()
        .filter_map(|word| {
            LEAVING
                .iter()
                .find(|option| {
                    word == **option
                        || word.starts_with(&format!("{option}="))
                        || (option.len() == 2
                            && !option.starts_with("--")
                            && word.starts_with(**option)
                            && !word.starts_with("--"))
                })
                .map(|option| (*option).to_owned())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{leaving, options, watched};

    /// The files that the rule reads are a project's `pyproject.toml` and a
    /// `conftest.py`, anywhere in the tree.
    ///
    /// Scenario: four paths under a model: its `pyproject.toml`, a
    /// `conftest.py` of its tests, a file whose name begins with `conftest` and
    /// goes on, and a file whose name begins with `pyproject.toml` and goes on.
    ///
    /// Expected behavior:
    /// - the `pyproject.toml` and the `conftest.py` are read;
    /// - the other two are not.
    #[test]
    fn the_files_read_are_a_project_and_a_conftest_anywhere() {
        assert!(watched("models/reference/pyproject.toml"));
        assert!(watched("models/reference/tests/conftest.py"));
        assert!(!watched("models/reference/tests/conftest_planted.py"));
        assert!(!watched("models/reference/pyproject.toml.txt"));
    }

    /// Each word of `addopts` that leaves a test out is read as its option.
    ///
    /// Scenario: a value of `addopts` that holds `-q`, `--deselect` joined to
    /// its path by `=`, `-k` joined to its word, `-p no:randomly`,
    /// `--strict-markers`, `-ra` and `-m smoke`.
    ///
    /// Expected behavior:
    /// - the options read are, in order, `--deselect`, `-k`, `-p` and `-m`, and
    ///   no other.
    #[test]
    fn each_word_that_leaves_a_test_out_is_read_as_its_option() {
        assert_eq!(
            leaving("-q --deselect=tests/x.py -kslow -p no:randomly --strict-markers -ra -m smoke"),
            ["--deselect", "-k", "-p", "-m"]
        );
    }

    /// An option that leaves tests out, which the change adds, is found at its
    /// line, and one that the base held is not.
    ///
    /// Scenario: a `pyproject.toml` whose `[tool.pytest.ini_options]` at the
    /// base gives `addopts` as `-k slow` and `testpaths` as `tests`, and in the
    /// change adds `--deselect` and `-q` to `addopts`, at line 2, and narrows
    /// `testpaths`, at line 3; the same text against itself; and a file that is
    /// new in the change, whose `[tool.pytest]` gives `addopts` as a list with
    /// `-m`.
    ///
    /// Expected behavior:
    /// - the change is found as `addopts` at line 2 and `testpaths` at line 3,
    ///   and nothing else;
    /// - the text against itself gives nothing;
    /// - the new file is found once, as
    ///   ``The change adds `-m` to pytest's `addopts`, which leaves tests out of the run``.
    #[test]
    fn an_option_the_change_adds_is_found_and_one_the_base_held_is_not() {
        let was = "[tool.pytest.ini_options]\naddopts = \"-k slow\"\ntestpaths = [\"tests\"]\n";
        let now = "[tool.pytest.ini_options]\naddopts = \"-k slow --deselect tests/test_synopsis.py -q\"\ntestpaths = [\"tests/kernel\"]\n";

        let found: Vec<(String, u32)> = options("m/pyproject.toml", was, now)
            .into_iter()
            .map(|(_, name, line, _)| (name, line))
            .collect();

        assert_eq!(
            found,
            [("addopts".to_owned(), 2), ("testpaths".to_owned(), 3)]
        );
        assert_eq!(options("m/pyproject.toml", now, now), []);
        assert_eq!(
            options(
                "m/pyproject.toml",
                "",
                "[tool.pytest]\naddopts = [\"-m\", \"fast\"]\n"
            )
            .into_iter()
            .map(|(_, _, _, what)| what)
            .collect::<Vec<String>>(),
            ["The change adds `-m` to pytest's `addopts`, which leaves tests out of the run"]
        );
    }
}
