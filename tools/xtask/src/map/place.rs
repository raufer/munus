// SPDX-License-Identifier: Apache-2.0
//! Where a crate's folder puts it (MAP-002): `crates/<row>/<crate>`,
//! `crates/<row>` for a row that is one crate, the folder of a layer of a
//! context, or `tools/<name>` for a tool that the map lists. A folder that is
//! none of these puts the crate nowhere, and so does a folder whose name is
//! not its crate's. A tool whose map lists crates for its tests alone has no
//! example and no bench: Cargo gives those every dependency of the tests, so
//! the list would reach them.

use crate::finding::Finding;
use crate::finding::lints::House;
use crate::map::table::{Holds, Table, Tool, quoted};
use crate::map::workspace::{Member, PUBLISHED, published};

/// The id of a crate that sits in no row, context, layer or tool.
pub const LINT: House = House::Map002;

/// Names where the map puts a crate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// In a row that is not the contexts' own.
    Row(String),
    /// In a layer of a context.
    Layer {
        /// The context.
        context: String,
        /// The layer.
        layer: String,
    },
    /// A member outside the rows, under `tools/`.
    Tool(String),
}

impl Place {
    /// Returns the place as a reader names it, such as ``layer `api` of context `plane` ``.
    #[must_use]
    pub fn shown(&self) -> String {
        match self {
            Self::Row(row) => format!("row `{row}`"),
            Self::Layer { context, layer } => format!("layer `{layer}` of context `{context}`"),
            Self::Tool(tool) => format!("tool `{tool}`"),
        }
    }

    /// Returns the row the place is in; the contexts' row for a layer, and
    /// none for a tool.
    #[must_use]
    pub fn row<'t>(&'t self, table: &'t Table) -> Option<&'t str> {
        match self {
            Self::Row(row) => Some(row),
            Self::Layer { .. } => table.contexts_row().map(|row| row.name.as_str()),
            Self::Tool(_) => None,
        }
    }
}

/// Returns where the map puts a member, or the finding that says it is
/// nowhere. A folder that names a place but not its crate is a finding too,
/// and the crate keeps the place, so that its imports are still judged; a
/// tool so named is also judged for an example or a bench beside a list for
/// its tests alone, so that both findings come in one run.
#[must_use]
pub fn locate(table: &Table, member: &Member) -> (Option<Place>, Vec<Finding>) {
    let parts: Vec<&str> = member.folder.split('/').collect();
    let place = match parts.as_slice() {
        ["tools", tool] => {
            return match table.tools.iter().find(|known| known.name == *tool) {
                Some(known) => (
                    Some(Place::Tool((*tool).to_owned())),
                    named(member, tool, tool)
                        .into_iter()
                        .chain(programs_beside(member, known))
                        .collect(),
                ),
                None => (None, vec![unlisted_tool(member, tool)]),
            };
        }
        ["crates", row] => table
            .row(row)
            .filter(|(_, found)| found.holds == Holds::Itself)
            .map(|_| (Place::Row((*row).to_owned()), *row)),
        ["crates", row, leaf] => table
            .row(row)
            .filter(|(_, found)| found.holds == Holds::Crates)
            .map(|_| (Place::Row((*row).to_owned()), *leaf)),
        ["crates", row, context, layer, leaf] => table
            .row(row)
            .filter(|(_, found)| found.holds == Holds::Contexts)
            .filter(|_| table.contexts.iter().any(|known| known.name == *context))
            .filter(|_| table.layer(layer).is_some())
            .map(|_| {
                let place = Place::Layer {
                    context: (*context).to_owned(),
                    layer: (*layer).to_owned(),
                };
                (place, *leaf)
            }),
        _ => None,
    };
    match place {
        Some((place, leaf)) => (
            Some(place),
            named(member, leaf, &published(leaf)).into_iter().collect(),
        ),
        None => (None, vec![nowhere(table, member)]),
    }
}

/// The finding when a crate's package is not named for its folder: a tool
/// by the folder's name, `wanted`, and a crate of the product by the name it
/// is published under ([`published`]).
fn named(member: &Member, leaf: &str, wanted: &str) -> Option<Finding> {
    (wanted != member.name).then(|| {
        Finding::new(
            LINT,
            &member.manifest,
            1,
            &format!(
                "The crate `{}` sits in the folder `{}`, whose name is `{leaf}`, so its package is named `{wanted}`: a crate of the product is published as `{PUBLISHED}` and its folder's name, the program as `{}` alone, and a tool by its folder's name.",
                member.name,
                member.folder,
                published("munus")
            ),
            &format!(
                "Name the package `{wanted}`, or rename the folder, and change its entry in `members` of the root `Cargo.toml` with it."
            ),
        )
    })
}

/// The finding when a tool whose map lists crates for its tests alone has an
/// example or a bench, which Cargo gives those crates too.
fn programs_beside(member: &Member, tool: &Tool) -> Option<Finding> {
    let program = member.examples_and_benches.first()?;
    if tool.tests_may_import.is_empty() {
        return None;
    }
    let (name, tests) = (&tool.name, quoted(&tool.tests_may_import));
    Some(Finding::new(
        LINT,
        &member.manifest,
        1,
        &format!(
            "The tool `{name}` has the {program}, and `[tool.{name}]` in `crates/map.toml` lists {tests} for its tests alone, while Cargo gives an example or a bench every dependency of the tests."
        ),
        &format!(
            "Move the {program} out of `{name}`; or move the tests that need {tests} into a tool of their own with no example and no bench, and take `tests_may_import` out of `[tool.{name}]`."
        ),
    ))
}

fn unlisted_tool(member: &Member, tool: &str) -> Finding {
    Finding::new(
        LINT,
        &member.manifest,
        1,
        &format!(
            "The crate `{}` sits in `tools/{tool}`, and `crates/map.toml` lists no tool `{tool}`.",
            member.name
        ),
        &format!(
            "Add `[tool.{tool}]` with its `may_import` to `crates/map.toml`, or move the crate into a row's folder under `crates/`."
        ),
    )
}

fn nowhere(table: &Table, member: &Member) -> Finding {
    let rows: Vec<&str> = table.rows.iter().map(|row| row.name.as_str()).collect();
    let layers: Vec<&str> = table
        .layers
        .iter()
        .map(|layer| layer.name.as_str())
        .collect();
    let contexts = table
        .contexts_row()
        .map_or_else(|| "contexts".to_owned(), |row| row.name.clone());
    Finding::new(
        LINT,
        &member.manifest,
        1,
        &format!(
            "The crate `{}` sits in `{}`, which is the folder of no row, no layer of a context and no tool, so no rule of the map reaches it.",
            member.name, member.folder
        ),
        &format!(
            "Move it to `crates/<row>/{}`, with a row among {}, or to `crates/{contexts}/<context>/<layer>/{}`, with a layer among {}.",
            member.word,
            quoted(&rows),
            member.word,
            quoted(&layers)
        ),
    )
}

/// Returns the findings on `members` of the root `Cargo.toml`: an entry that
/// is a pattern, an entry named twice, and a crate on disk that no entry
/// names. `entries` are the entries with their lines, `disk` the folders of
/// the crates on disk.
#[must_use]
pub fn members(entries: &[(String, u32)], disk: &[String]) -> Vec<Finding> {
    let mut findings = Vec::new();
    let named: Vec<(String, u32)> = entries
        .iter()
        .map(|(entry, line)| (folder(entry), *line))
        .collect();
    for (index, (entry, line)) in named.iter().enumerate() {
        if entry.contains(['*', '?', '[']) {
            findings.push(Finding::new(
                LINT,
                "Cargo.toml",
                *line,
                &format!("`members` names crates by the pattern `{entry}`, so a crate put in its folder joins the workspace with no line of the change naming it."),
                "Name each crate's folder in `members`, one entry each.",
            ));
        } else if named
            .iter()
            .take(index)
            .any(|(earlier, _)| earlier == entry)
        {
            findings.push(Finding::new(
                LINT,
                "Cargo.toml",
                *line,
                &format!("`members` names `{entry}` a second time, and cargo keeps one of the two without a word."),
                "Remove this entry, so that each crate is named once.",
            ));
        }
    }
    let left_out = disk
        .iter()
        .filter(|found| !named.iter().any(|(entry, _)| names(entry, found)));
    for crate_folder in left_out {
        findings.push(Finding::new(
            LINT,
            &format!("{crate_folder}/Cargo.toml"),
            1,
            &format!("The crate in `{crate_folder}` is not named in `members` of the root `Cargo.toml`, so no stage of `verify` builds, lints or tests it."),
            &format!("Add `\"{crate_folder}\"` to `members` in the root `Cargo.toml`, or remove the folder."),
        ));
    }
    findings
}

/// Whether an entry of `members` names the crate in `crate_folder`: the same
/// folder, or a pattern that holds it, which is already its own finding. A
/// pattern holds a folder of as many parts, each part matched in turn.
fn names(entry: &str, crate_folder: &str) -> bool {
    let (wanted, found): (Vec<&str>, Vec<&str>) = (
        entry.split('/').collect(),
        crate_folder.split('/').collect(),
    );
    wanted.len() == found.len()
        && wanted
            .iter()
            .zip(&found)
            .all(|(pattern, part)| matches(pattern.as_bytes(), part.as_bytes()))
}

/// Whether one part of a path matches one part of a pattern: `*` stands for
/// any run of characters, `?` for one, and a part with a `[` for any part,
/// since cargo reads a class there that this lint does not.
fn matches(pattern: &[u8], part: &[u8]) -> bool {
    if pattern.contains(&b'[') {
        return true;
    }
    match (pattern.split_first(), part.split_first()) {
        (None, None) => true,
        (Some((b'*', rest)), _) => {
            matches(rest, part)
                || part
                    .split_first()
                    .is_some_and(|(_, tail)| matches(pattern, tail))
        }
        (Some((b'?', rest)), Some((_, tail))) => matches(rest, tail),
        (Some((wanted, rest)), Some((found, tail))) => wanted == found && matches(rest, tail),
        (Some(_), None) | (None, Some(_)) => false,
    }
}

/// An entry of `members` as a folder from the root.
fn folder(entry: &str) -> String {
    entry
        .trim_start_matches("./")
        .trim_end_matches('/')
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::{Place, folder, matches, members};

    /// A place of the map is shown as a reader names it.
    ///
    /// Scenario: three places: the layer `api` of the context `plane`, the row
    /// `cli`, and the tool `xtask`.
    ///
    /// Expected behavior:
    /// - the layer is shown as ``layer `api` of context `plane` ``;
    /// - the row is shown as ``row `cli` ``;
    /// - the tool is shown as ``tool `xtask` ``.
    #[test]
    fn a_place_is_shown_as_a_reader_names_it() {
        let layer = Place::Layer {
            context: "plane".to_owned(),
            layer: "api".to_owned(),
        };

        assert_eq!(layer.shown(), "layer `api` of context `plane`");
        assert_eq!(Place::Row("cli".to_owned()).shown(), "row `cli`");
        assert_eq!(Place::Tool("xtask".to_owned()).shown(), "tool `xtask`");
    }

    /// An entry of `members` is a folder from the root.
    ///
    /// Scenario: an entry of the root manifest's `members` written with a
    /// leading `./` and a closing slash.
    ///
    /// Expected behavior:
    /// - it is the folder `crates/wire`.
    #[test]
    fn an_entry_of_members_is_a_folder_from_the_root() {
        assert_eq!(folder("./crates/wire/"), "crates/wire");
    }

    /// An entry of `members` that is a pattern, an entry named twice, and a
    /// crate that no entry names are each one finding.
    ///
    /// Scenario: the root manifest's `members` lists `crates/wire` at line 3,
    /// the pattern `crates/utils/*` at line 4 and `./crates/wire` again at line
    /// 5; on disk are the crates `crates/cli/client`, `crates/utils/egress` and
    /// `crates/wire`.
    ///
    /// Expected behavior:
    /// - the findings are, in order, at line 4 and at line 5 of `Cargo.toml`,
    ///   and at line 1 of the manifest of `crates/cli/client`, and no other.
    #[test]
    fn a_pattern_a_repeat_and_a_crate_left_out_are_each_one_finding() {
        let entries = [
            ("crates/wire".to_owned(), 3),
            ("crates/utils/*".to_owned(), 4),
            ("./crates/wire".to_owned(), 5),
        ];
        let disk = [
            "crates/cli/client".to_owned(),
            "crates/utils/egress".to_owned(),
            "crates/wire".to_owned(),
        ];

        let found: Vec<(String, u32)> = members(&entries, &disk)
            .into_iter()
            .map(|finding| (finding.path, finding.line))
            .collect();

        assert_eq!(
            found,
            [
                ("Cargo.toml".to_owned(), 4),
                ("Cargo.toml".to_owned(), 5),
                ("crates/cli/client/Cargo.toml".to_owned(), 1),
            ]
        );
    }

    /// A pattern of `members` holds what it matches part by part, and no folder
    /// deeper.
    ///
    /// Scenario: the root manifest's `members` lists the patterns
    /// `crates/*/cli` at line 3 and `crates/utils/*` at line 4; on disk are the
    /// crates `crates/cli/cli`, `crates/connectors/mcp`,
    /// `crates/utils/deep/inner` and `crates/utils/egress`.
    ///
    /// Expected behavior:
    /// - the findings are, in order, each pattern at its line of `Cargo.toml`,
    ///   and the crates `crates/connectors/mcp` and `crates/utils/deep/inner`,
    ///   which neither pattern holds, at line 1 of their manifests.
    #[test]
    fn a_pattern_holds_what_it_matches_part_by_part_and_nothing_deeper() {
        let entries = [
            ("crates/*/cli".to_owned(), 3),
            ("crates/utils/*".to_owned(), 4),
        ];
        let disk = [
            "crates/cli/cli",
            "crates/connectors/mcp",
            "crates/utils/deep/inner",
            "crates/utils/egress",
        ]
        .map(str::to_owned);

        let places: Vec<String> = members(&entries, &disk)
            .iter()
            .map(|finding| format!("{}:{}", finding.path, finding.line))
            .collect();

        assert_eq!(
            places,
            [
                "Cargo.toml:3",
                "Cargo.toml:4",
                "crates/connectors/mcp/Cargo.toml:1",
                "crates/utils/deep/inner/Cargo.toml:1",
            ]
        );
    }

    /// One part of a pattern matches one part of a path, by `*`, `?` and a
    /// class.
    ///
    /// Scenario: the part `utils` of a path, against the patterns `*`, `ut*`,
    /// `*ls`, `u?ils`, `utils`, `[a-z]*` and `*t*l*`; and against `util`, `?`,
    /// `x*`, `*x`, `u?l` and `utilss`.
    ///
    /// Expected behavior:
    /// - each pattern of the first group matches it;
    /// - no pattern of the second group matches it.
    #[test]
    fn one_part_of_a_pattern_matches_one_part_of_a_path() {
        for pattern in ["*", "ut*", "*ls", "u?ils", "utils", "[a-z]*", "*t*l*"] {
            assert!(matches(pattern.as_bytes(), b"utils"), "{pattern}");
        }
        for pattern in ["util", "?", "x*", "*x", "u?l", "utilss"] {
            assert!(!matches(pattern.as_bytes(), b"utils"), "{pattern}");
        }
    }
}
