// SPDX-License-Identifier: Apache-2.0
//! `MAP-002` for a tool: nothing imports a tool, and a tool imports what its `may_import` lists,
//! and in its tests what its `tests_may_import` lists too, so long as none of its examples and
//! benches names it: Cargo gives them every dependency of the tests.

use super::{Breach, Placed, Verdict, may, verb};
use crate::map::place::{self, Place};
use crate::map::programs::spelled;
use crate::map::table::{Table, quoted};
use crate::map::workspace::{Dependency, Section};

/// `MAP-002` for an import of a tool, or a tool's import: what its `may_import` lists, and in
/// its tests what its `tests_may_import` lists too, unless an example or a bench names it.
pub(super) fn tools(
    table: &Table,
    from: &Placed<'_>,
    to: &Placed<'_>,
    dependency: &Dependency,
) -> Verdict {
    let section = dependency.section;
    let verb = verb(section);
    let (a, b) = (&from.member.word, &to.member.word);
    if let Place::Tool(_) = to.place {
        return Verdict::Breaks(Breach {
            lint: place::LINT,
            message: format!(
                "`{a}` {verb} `{b}`, the tool in `{}`, and nothing imports a tool.",
                to.member.folder
            ),
            fix: format!(
                "Remove the dependency, and move what both need into a crate that `{a}` may import."
            ),
        });
    }
    let Place::Tool(tool) = &from.place else {
        return Verdict::Silent;
    };
    let known = table.tools.iter().find(|known| &known.name == tool);
    let (may_import, tests) = known.map_or((&[][..], &[][..]), |known| {
        (
            known.may_import.as_slice(),
            known.tests_may_import.as_slice(),
        )
    });
    if may_import.contains(b) {
        return Verdict::Holds;
    }
    if section == Section::Tests && tests.contains(b) {
        let name = spelled(&dependency.key);
        return match from.named.get(&name) {
            None => Verdict::Holds,
            Some(mention) => Verdict::Breaks(Breach {
                lint: place::LINT,
                message: format!(
                    "The tool `{a}` {verb} `{b}`, which `tests_may_import` of `[tool.{tool}]` in `crates/map.toml` lists for its tests alone, and its {} names `{name}` at line {} of `{}`, while Cargo gives an example or a bench every dependency of the tests.",
                    mention.program, mention.line, mention.file
                ),
                fix: format!(
                    "Take `{name}` out of the {}, or move the {} to a crate whose tests do not depend on `{b}`.",
                    mention.program, mention.program
                ),
            }),
        };
    }
    let also = if tests.is_empty() {
        String::new()
    } else {
        format!(", and in its tests {} too", quoted(tests))
    };
    let fix = if tests.contains(b) {
        format!(
            "Move the dependency to `[dev-dependencies]`: `tests_may_import` of `[tool.{tool}]` in `crates/map.toml` lists `{b}` for the tests of `{a}` alone."
        )
    } else {
        format!(
            "Remove the dependency: `[tool.{tool}]` in `crates/map.toml` lists what `{a}` may import."
        )
    };
    Verdict::Breaks(Breach {
        lint: place::LINT,
        message: format!(
            "The tool `{a}` {verb} `{b}`, and the tool `{a}` {}{also}.",
            may(may_import)
        ),
        fix,
    })
}
