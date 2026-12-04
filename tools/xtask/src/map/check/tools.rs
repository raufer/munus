// SPDX-License-Identifier: Apache-2.0
//! The tools' lists: a tool names another only in `tests_may_import`, names
//! itself in neither list, and no tools list each other there, around a circle
//! of any length. Each fault is told in the same run as the others.

use super::Check;
use crate::map::table::{Table, quoted};

impl Check<'_> {
    /// A tool names another only in `tests_may_import`, and itself in neither
    /// list; and no tools list each other there: Cargo takes such a circle
    /// through the tests, and then no one of them is tested without the
    /// others' libraries. A circle is one fault, at the first of its tools by
    /// name, read without the tools that name themselves, which are each a
    /// fault of their own.
    pub(super) fn tools(&mut self, table: &Table) {
        let tool = |name: &String| table.tools.iter().any(|known| &known.name == name);
        for known in &table.tools {
            let name = &known.name;
            for named in known.may_import.iter().filter(|named| tool(named)) {
                if named == name {
                    self.refuse(
                        &format!("tool.{name}"),
                        &format!(
                            "`may_import` of `[tool.{name}]` names `{name}` itself, and a tool takes its own library without naming it."
                        ),
                        &format!("Take `{name}` out of its own `may_import`."),
                    );
                } else {
                    self.refuse(
                        &format!("tool.{name}"),
                        &format!(
                            "`may_import` of `[tool.{name}]` names the tool `{named}`, and a tool imports another in its tests alone."
                        ),
                        &format!("Move `{named}` to `tests_may_import` of `[tool.{name}]`."),
                    );
                }
            }
            if known.tests_may_import.contains(name) {
                self.refuse(
                    &format!("tool.{name}"),
                    &format!(
                        "`tests_may_import` of `[tool.{name}]` names `{name}` itself, and a tool's tests take its own library without naming it."
                    ),
                    &format!("Take `{name}` out of its own `tests_may_import`."),
                );
            }
        }
        let reach = |from: &String| {
            let mut reached: Vec<&String> = Vec::new();
            let mut pending = vec![from];
            while let Some(at) = pending.pop() {
                let next = table
                    .tools
                    .iter()
                    .filter(|known| &known.name == at)
                    .flat_map(|known| known.tests_may_import.iter())
                    .filter(|name| tool(name) && *name != at);
                for name in next {
                    if !reached.contains(&name) {
                        reached.push(name);
                        pending.push(name);
                    }
                }
            }
            reached
        };
        for known in &table.tools {
            let name = &known.name;
            let mut circle: Vec<&String> = reach(name)
                .into_iter()
                .filter(|other| reach(other).contains(&name))
                .collect();
            circle.sort();
            if circle.first() == Some(&name) {
                self.refuse(
                    &format!("tool.{name}"),
                    &format!(
                        "The tools {} list each other in `tests_may_import`, around a circle, so that no one of them is tested without the libraries of the others.",
                        quoted(&circle)
                    ),
                    "Take one of the tools out of another's `tests_may_import`, and move what the tests take from it into a crate the map lets each import.",
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::map::read::read;

    /// The tree's own map.
    const MAP: &str = include_str!("../../../../../crates/map.toml");

    /// The `[map]` findings of the tree's map with `old` replaced by `new`, as
    /// `line: message — fix`.
    fn told(old: &str, new: &str) -> Vec<String> {
        assert!(MAP.contains(old), "{old}");
        read(&MAP.replacen(old, new, 1)).map_or_else(
            |found| {
                found
                    .into_iter()
                    .map(|finding| {
                        format!("{}: {} — {}", finding.line, finding.message, finding.fix)
                    })
                    .collect()
            },
            |_| Vec::new(),
        )
    }

    /// A tool that names itself is told so in either list, beside a circle
    /// it is part of, in one run; and a circle's fix fits any length.
    ///
    /// Scenario: the tree's map with one change. What varies is the change:
    /// `xtask` in its own `may_import`; `replay` in its own
    /// `tests_may_import` beside `replay-machine`, which closes a circle with
    /// `replay` in those of `replay-machine`; and a circle of three, `replay`'s
    /// tests taking `xtask` and `xtask`'s taking `replay-machine`.
    ///
    /// Expected behavior:
    /// - `xtask` names itself in `may_import`, at line 120, and is told to take
    ///   itself out, not to move itself to `tests_may_import`;
    /// - `replay` names itself in `tests_may_import`, and `replay` and
    ///   `replay-machine` list each other, two findings at line 123 in the one
    ///   run;
    /// - the circle of three is one finding at line 124, whose fix speaks of
    ///   the tests, not of both.
    #[test]
    fn a_tool_naming_itself_is_told_so_beside_its_circle_in_one_run() {
        let cases: [(&str, &str, &[&str]); 3] = [
            (
                "[tool.xtask]\nmay_import = []",
                "[tool.xtask]\nmay_import = [\"xtask\"]",
                &[
                    "120: `may_import` of `[tool.xtask]` names `xtask` itself, and a tool takes its own library without naming it. — Take `xtask` out of its own `may_import`.",
                ],
            ),
            (
                "may_import = [\"kernel\", \"cel\", \"wire\"]",
                "may_import = [\"kernel\", \"cel\", \"wire\"]\ntests_may_import = [\"replay\", \"replay-machine\"]",
                &[
                    "123: `tests_may_import` of `[tool.replay]` names `replay` itself, and a tool's tests take its own library without naming it. — Take `replay` out of its own `tests_may_import`.",
                    "123: The tools `replay` and `replay-machine` list each other in `tests_may_import`, around a circle, so that no one of them is tested without the libraries of the others. — Take one of the tools out of another's `tests_may_import`, and move what the tests take from it into a crate the map lets each import.",
                ],
            ),
            (
                "[tool.xtask]\nmay_import = []\n\n[tool.replay]\nmay_import = [\"kernel\", \"cel\", \"wire\"]",
                "[tool.xtask]\nmay_import = []\ntests_may_import = [\"replay-machine\"]\n\n[tool.replay]\nmay_import = [\"kernel\", \"cel\", \"wire\"]\ntests_may_import = [\"xtask\"]",
                &[
                    "124: The tools `replay`, `replay-machine` and `xtask` list each other in `tests_may_import`, around a circle, so that no one of them is tested without the libraries of the others. — Take one of the tools out of another's `tests_may_import`, and move what the tests take from it into a crate the map lets each import.",
                ],
            ),
        ];
        for (old, new, expected) in cases {
            assert_eq!(told(old, new), expected);
        }
    }
}
