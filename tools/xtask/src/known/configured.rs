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
//! - **A conftest** is read through ast-grep, as the tests are ([`RULES`]): a
//!   hook that can leave a test out, an assignment of `collect_ignore`,
//!   `collect_ignore_glob`, `pytestmark` or `pytest_plugins`, and a call that
//!   skips, marks or deselects. Each is named by the function at the module's
//!   top level that holds it, else by itself; a name that the change holds
//!   more often than the base is a finding.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;
use toml::de::{DeTable, DeValue};

use crate::changed::Changed;
use crate::context::Context;
use crate::finding::{Finding, Outcome};
use crate::known::branch::{TEST_CHANGE, Trailer, at_base};
use crate::known::weakened::{LINT, given, named, scanned, written};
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

/// The rules that read what a `conftest.py` holds that can leave a test out.
pub const RULES: &str = r"id: conftest-switch
language: Python
rule:
  any:
    - kind: function_definition
      has:
        field: name
        regex: ^pytest_(collection_modifyitems|ignore_collect|collect_file|pycollect_makemodule|pycollect_makeitem|collection|deselected|configure|runtest_setup|runtest_call|runtest_protocol|runtest_makereport|report_teststatus)$
        pattern: $NAME
    - kind: assignment
      has:
        field: left
        regex: ^(collect_ignore|collect_ignore_glob|pytestmark|pytest_plugins)$
        pattern: $NAME
    - kind: call
      has:
        field: function
        regex: (^|\.)(skip|skipif|xfail|importorskip|skipTest|deselect|add_marker|pytest_deselected)$
        pattern: $NAME
---
id: conftest-def
language: Python
rule:
  kind: function_definition
  inside:
    kind: module
  has:
    field: name
    pattern: $NAME
";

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
        match conftest_findings(context, system, &conftests, &base) {
            Ok(more) => found.extend(more),
            Err(failed) => return failed,
        }
    }
    Outcome::found(
        found
            .into_iter()
            .filter(|(path, name, _, _)| !named(&format!("{path}::{name}"), trailers))
            .map(|(path, name, line, what)| {
                Finding::new(
                    LINT,
                    &path,
                    line,
                    &format!("{what}, and no commit of the branch carries a `{TEST_CHANGE}` trailer that names it"),
                    &format!(
                        "Keep every test in the run, or add the trailer `{TEST_CHANGE}: {path}::{name} <reason>` to a commit of the branch"
                    ),
                )
            })
            .collect(),
    )
}

/// One thing that leaves a test out: its file, its name, its line in the
/// change, and what it does, as the start of a sentence.
type Left = (String, String, u32, String);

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
fn table<'a, 'i>(value: Option<&'a toml::Spanned<DeValue<'i>>>) -> Option<&'a DeTable<'i>> {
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

/// Returns what each changed `conftest.py` adds that can leave a test out,
/// reading the base's copies in `base` and the change's files.
fn conftest_findings(
    context: &Context,
    system: &dyn System,
    conftests: &[&str],
    base: &BTreeMap<String, String>,
) -> Result<Vec<Left>, Outcome> {
    let held: Vec<(String, String)> = conftests
        .iter()
        .filter_map(|path| {
            base.get(*path)
                .map(|text| ((*path).to_owned(), text.clone()))
        })
        .collect();
    let mut files = written(context, system, &held)?;
    let copies: Vec<String> = files.clone();
    files.extend(conftests.iter().map(|path| (*path).to_owned()));
    let stdout = scanned(context, system, RULES, &files)?;
    let read = switches(&stdout, &files, context);
    let mut found = Vec::new();
    for path in conftests {
        let copy = held
            .iter()
            .position(|(held, _)| held == path)
            .and_then(|at| copies.get(at));
        let was = copy
            .and_then(|copy| read.get(copy))
            .cloned()
            .unwrap_or_default();
        let now = read.get(*path).cloned().unwrap_or_default();
        found.extend(added(path, &was, &now));
    }
    Ok(found)
}

/// Returns each name that a conftest's switches, `now`, hold more often than
/// the base's, `was`, each once, at its first line in `now`.
#[must_use]
pub fn added(path: &str, was: &[(String, u32)], now: &[(String, u32)]) -> Vec<Left> {
    let mut seen: Vec<&str> = Vec::new();
    let mut found = Vec::new();
    for (name, line) in now {
        if seen.contains(&name.as_str()) {
            continue;
        }
        seen.push(name);
        let count = |list: &[(String, u32)]| list.iter().filter(|(held, _)| held == name).count();
        if count(now) > count(was) {
            found.push((
                path.to_owned(),
                name.clone(),
                *line,
                format!(
                    "The change adds `{name}` to a `conftest.py`, which can skip or deselect a test"
                ),
            ));
        }
    }
    found
}

/// One match of the rules of [`RULES`]: its rule, its bytes, its line and the
/// name it binds.
struct Match {
    rule: String,
    start: u64,
    end: u64,
    line: u32,
    name: String,
}

/// Returns, for each file that ast-grep printed matches for, by the path it
/// was given, each switch's name and line, in the order of their lines.
fn switches(
    stdout: &str,
    files: &[String],
    context: &Context,
) -> BTreeMap<String, Vec<(String, u32)>> {
    let mut by_file: BTreeMap<String, Vec<Match>> = BTreeMap::new();
    for found in stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
    {
        let text = |at: &str| found.pointer(at).and_then(Value::as_str).map(str::to_owned);
        let number = |at: &str| found.pointer(at).and_then(Value::as_u64);
        let (Some(file), Some(rule), Some(start), Some(end), Some(line)) = (
            text("/file"),
            text("/ruleId"),
            number("/range/byteOffset/start"),
            number("/range/byteOffset/end"),
            number("/range/start/line"),
        ) else {
            continue;
        };
        by_file
            .entry(given(file, files, context))
            .or_default()
            .push(Match {
                rule,
                start,
                end,
                // ast-grep counts lines from 0.
                line: u32::try_from(line + 1).unwrap_or(u32::MAX),
                name: text("/metaVariables/single/NAME/text").unwrap_or_default(),
            });
    }
    by_file
        .into_iter()
        .map(|(file, matches)| {
            let mut named: Vec<(String, u32)> = matches
                .iter()
                .filter(|found| found.rule == "conftest-switch")
                .map(|switch| {
                    let holder = matches
                        .iter()
                        .filter(|def| {
                            def.rule == "conftest-def"
                                && def.start <= switch.start
                                && switch.end <= def.end
                        })
                        .min_by_key(|def| def.start);
                    (
                        holder.map_or_else(|| switch.name.clone(), |def| def.name.clone()),
                        switch.line,
                    )
                })
                .collect();
            named.sort_by_key(|(_, line)| *line);
            (file, named)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{added, leaving, options, watched};

    #[test]
    fn a_name_the_change_holds_more_often_than_the_base_is_found_once_at_its_first_line() {
        let switch = |name: &str, line: u32| (name.to_owned(), line);
        let was = [
            switch("pytest_collection_modifyitems", 4),
            switch("pytest_collection_modifyitems", 7),
        ];
        let one_more = [
            switch("pytest_configure", 2),
            switch("pytest_collection_modifyitems", 5),
            switch("pytest_collection_modifyitems", 8),
            switch("pytest_collection_modifyitems", 9),
        ];

        let found: Vec<(String, u32)> = added("c.py", &was, &one_more)
            .into_iter()
            .map(|(_, name, line, _)| (name, line))
            .collect();

        assert_eq!(
            found,
            [
                switch("pytest_configure", 2),
                switch("pytest_collection_modifyitems", 5)
            ]
        );
        assert_eq!(added("c.py", &was, &was), []);
    }

    #[test]
    fn the_files_read_are_a_project_and_a_conftest_anywhere() {
        assert!(watched("models/reference/pyproject.toml"));
        assert!(watched("models/reference/tests/conftest.py"));
        assert!(!watched("models/reference/tests/conftest_planted.py"));
        assert!(!watched("models/reference/pyproject.toml.txt"));
    }

    #[test]
    fn each_word_that_leaves_a_test_out_is_read_as_its_option() {
        assert_eq!(
            leaving("-q --deselect=tests/x.py -kslow -p no:randomly --strict-markers -ra -m smoke"),
            ["--deselect", "-k", "-p", "-m"]
        );
    }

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
