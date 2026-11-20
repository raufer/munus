// SPDX-License-Identifier: Apache-2.0
//! What a `conftest.py` holds that can skip or deselect a test, read through
//! ast-grep with [`RULES`], over the base's copy and the change's file.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::context::Context;
use crate::finding::Outcome;
use crate::known::configured::Left;
use crate::known::weakened::{given, scanned, written};
use crate::system::System;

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

/// Returns what each changed `conftest.py` adds that can leave a test out,
/// reading the base's copies in `base` and the change's files.
pub(super) fn findings(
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
    use super::added;

    /// A name that a conftest's change holds more often than its base is found
    /// once, at its first line.
    ///
    /// Scenario: a `conftest.py` whose base holds
    /// `pytest_collection_modifyitems` twice, at lines 4 and 7, and whose
    /// change holds `pytest_configure` once, at line 2, and
    /// `pytest_collection_modifyitems` three times, at lines 5, 8 and 9; and
    /// the base against itself.
    ///
    /// Expected behavior:
    /// - the change is found as `pytest_configure` at line 2 and
    ///   `pytest_collection_modifyitems` at line 5, its first line, each once;
    /// - the base against itself gives nothing.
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
}
