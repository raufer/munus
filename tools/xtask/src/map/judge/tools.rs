// SPDX-License-Identifier: Apache-2.0
//! `MAP-002` for a tool: no crate of the rows imports a tool, and a tool imports what its
//! `may_import` lists, and in its tests what its `tests_may_import` lists too. A tool imports
//! another in its tests alone. That a tool with such a list has no example and no bench, which
//! Cargo would give the tests' dependencies, is held where the tool is placed (`map/place.rs`);
//! that the map names a tool for tests alone, and no circle of tools, by the map's own checks
//! (`map/check.rs`).

use super::{Breach, Placed, Verdict, may, verb};
use crate::map::place::{self, Place};
use crate::map::table::{Table, quoted};
use crate::map::workspace::Section;

/// `MAP-002` for an import of a tool by a crate of the rows, or a tool's import: what its
/// `may_import` lists, and in its tests what its `tests_may_import` lists too.
pub(super) fn tools(
    table: &Table,
    from: &Placed<'_>,
    to: &Placed<'_>,
    section: Section,
) -> Verdict {
    let verb = verb(section);
    let (a, b) = (&from.member.word, &to.member.word);
    if let (Place::Tool(_), Place::Row(_) | Place::Layer { .. }) = (&to.place, &from.place) {
        return Verdict::Breaks(Breach {
            lint: place::LINT,
            message: format!(
                "`{a}` {verb} `{b}`, the tool in `{}`, and no crate of the rows imports a tool.",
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
    if matches!(to.place, Place::Tool(_)) && section != Section::Tests {
        return Verdict::Breaks(Breach {
            lint: place::LINT,
            message: format!(
                "The tool `{a}` {verb} `{b}`, another tool, and a tool imports another in its tests alone."
            ),
            fix: format!(
                "Move the dependency to `[dev-dependencies]`, or move what `{a}` needs of `{b}` into a crate that the map lets both import."
            ),
        });
    }
    let known = table.tools.iter().find(|known| &known.name == tool);
    let (may_import, tests) = known.map_or((&[][..], &[][..]), |known| {
        (
            known.may_import.as_slice(),
            known.tests_may_import.as_slice(),
        )
    });
    if may_import.contains(b) || (section == Section::Tests && tests.contains(b)) {
        return Verdict::Holds;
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
