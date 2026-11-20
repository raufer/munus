// SPDX-License-Identifier: Apache-2.0
//! Reads `crates/map.toml`, the map of what each row, context and layer may
//! import, and refuses a map that the lint cannot judge by.
//!
//! A map with a fault is a finding of its own, `[map]`, at the faulty line,
//! and no crate is judged by it. Every key the map may hold is read here, and
//! an unknown one is a fault, so that a mistyped rule never passes as no rule.

use toml::de::{DeTable, DeValue};

use crate::finding::Finding;
use crate::map::check;
use crate::map::reader::Reader;

/// The map's path, from the repository's root.
pub const PATH: &str = "crates/map.toml";

/// The id of a fault in the map itself.
pub const LINT: &str = "map";

/// Names what a row's folder holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    /// One folder for each crate, named for it.
    Crates,
    /// Nothing but the row's one crate, which has the row's name.
    Itself,
    /// One folder for each context, each holding the layers.
    Contexts,
}

/// Holds one row of the workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The row's name, which is its folder under `crates/`.
    pub name: String,
    /// What the row holds, in one sentence: the line a hub's map takes for it.
    pub says: String,
    /// What its folder holds.
    pub holds: Holds,
    /// The rows its crates may import.
    pub may_import: Vec<String>,
    /// The rows its crates never import, whatever `may_import` says (MAP-003).
    pub never_imports: Vec<String>,
}

/// Holds one context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Context {
    /// The context's name, which is its folder.
    pub name: String,
    /// What the context is, in one sentence: the line a hub's map takes for it.
    pub says: String,
    /// The layers of other contexts it may import, as `(context, layer)`.
    pub may_import: Vec<(String, String)>,
}

/// Holds one layer, the same in every context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    /// The layer's name, which is its folder in a context.
    pub name: String,
    /// What the layer holds, in one sentence: the line a hub's map takes for it.
    pub says: String,
    /// The layers of its own context, and the rows, that it may import.
    pub may_import: Vec<String>,
    /// The rows that alone may import it; empty when its importers are free.
    pub only_imported_by: Vec<String>,
    /// The endings of a test crate's name, such as `-memory` for a fake
    /// (MAP-001, MAP-012).
    pub test_suffixes: Vec<String>,
}

/// Names what a crate with a rule of its own may import.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Imports {
    /// No dependency at all, third-party crates included (MAP-004).
    Nothing,
    /// Nothing of the workspace (MAP-005).
    NothingOfTheWorkspace,
}

/// Holds a crate whose rule is stricter than its place's, or that has an
/// exception.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crate {
    /// The crate's name.
    pub name: String,
    /// What it may import, when that is stricter than its place.
    pub imports: Option<Imports>,
    /// The places whose tests alone may depend on it, as a context and,
    /// when it is narrower, a layer (MAP-007).
    pub tests_of: Vec<(String, Option<String>)>,
}

/// Holds a member outside the rows, in `tools/<name>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    /// The tool's name, which is its folder under `tools/`.
    pub name: String,
    /// The crates it may import.
    pub may_import: Vec<String>,
}

/// Holds the whole map, rows and layers from the top down.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    /// The rows, top to bottom.
    pub rows: Vec<Row>,
    /// The contexts.
    pub contexts: Vec<Context>,
    /// The layers, top to bottom.
    pub layers: Vec<Layer>,
    /// The crates with a rule of their own.
    pub crates: Vec<Crate>,
    /// The members outside the rows.
    pub tools: Vec<Tool>,
}

impl Table {
    /// Returns the row named `name`, and its depth from the top.
    #[must_use]
    pub fn row(&self, name: &str) -> Option<(usize, &Row)> {
        self.rows
            .iter()
            .enumerate()
            .find(|(_, row)| row.name == name)
    }

    /// Returns the layer named `name`, and its depth from the top.
    #[must_use]
    pub fn layer(&self, name: &str) -> Option<(usize, &Layer)> {
        self.layers
            .iter()
            .enumerate()
            .find(|(_, layer)| layer.name == name)
    }

    /// Returns the row whose folder holds the contexts.
    #[must_use]
    pub fn contexts_row(&self) -> Option<&Row> {
        self.rows.iter().find(|row| row.holds == Holds::Contexts)
    }

    /// Returns the rule of the crate named `name`, if it has one.
    #[must_use]
    pub fn rule(&self, name: &str) -> Option<&Crate> {
        self.crates.iter().find(|rule| rule.name == name)
    }
}

/// Reads the map from its text.
///
/// # Errors
///
/// Returns one `[map]` finding for each fault, at its line.
pub fn read(text: &str) -> Result<Table, Vec<Finding>> {
    let document = DeTable::parse(text).map_err(|error| {
        let at = error.span().map_or(0, |span| span.start);
        vec![fault(
            text,
            at,
            &format!(
                "The file is not TOML that can be read: {}",
                error.message().trim()
            ),
            "Correct the TOML at this line.",
        )]
    })?;
    let mut reader = Reader {
        text,
        faults: Vec::new(),
    };
    let (table, listed) = reader.table(document.get_ref());
    if !reader.faults.is_empty() {
        return Err(reader.faults);
    }
    let faults = check::consistent(&table, &listed, text, &lines(document.get_ref()));
    if faults.is_empty() {
        Ok(table)
    } else {
        Err(faults)
    }
}

/// The start of each section of the map, named `<section>.<name>`, and of
/// each top-level list, named as it is.
fn lines(document: &DeTable<'_>) -> Lines {
    let mut lines = Vec::new();
    for (section, value) in document {
        if let DeValue::Table(entries) = value.get_ref() {
            for name in entries.keys() {
                let named = format!("{}.{}", section.get_ref(), name.get_ref());
                lines.push((named, name.span().start));
            }
        } else {
            lines.push((section.get_ref().to_string(), section.span().start));
        }
    }
    lines
}

/// Returns a `[map]` finding at the line that holds byte `at` of `text`.
#[must_use]
pub fn fault(text: &str, at: usize, message: &str, fix: &str) -> Finding {
    Finding::new(LINT, PATH, line_of(text, at), message, fix)
}

/// Returns the line, counted from 1, that holds byte `at` of `text`.
#[must_use]
pub fn line_of(text: &str, at: usize) -> u32 {
    let count = text.get(..at).unwrap_or(text).split('\n').count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// The byte where each section of the map starts, for the checks that read
/// the map whole.
pub type Lines = Vec<(String, usize)>;

/// Holds the names of the three top-level lists, in order, repeats kept.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed {
    /// The names `rows` holds.
    pub rows: Vec<String>,
    /// The names `contexts` holds.
    pub contexts: Vec<String>,
    /// The names `layers` holds.
    pub layers: Vec<String>,
}

/// The names in backticks, joined as a list in prose.
#[must_use]
pub fn quoted(names: &[impl AsRef<str>]) -> String {
    let names: Vec<String> = names
        .iter()
        .map(|name| format!("`{}`", name.as_ref()))
        .collect();
    joined(&names)
}

/// The items joined as a list in prose: `a`, `a and b`, `a, b and c`.
#[must_use]
pub fn joined(items: &[String]) -> String {
    match items.split_last() {
        None => "nothing".to_owned(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn each_row_context_and_layer_keeps_its_says_line() {
        let table = read(include_str!("../../../../crates/map.toml")).unwrap_or_default();

        let row = table.row("hosts").map(|(_, row)| row.says.as_str());
        let context = table
            .contexts
            .iter()
            .find(|context| context.name == "search")
            .map(|context| context.says.as_str());
        let layer = table.layer("ports").map(|(_, layer)| layer.says.as_str());
        assert_eq!(row, Some("Programs. They compose, and hold no logic."));
        assert_eq!(context, Some("The supporting context."));
        assert_eq!(
            layer,
            Some("Traits that application calls and infrastructure implements.")
        );
        assert!(
            table.rows.iter().all(|row| !row.says.is_empty())
                && table
                    .contexts
                    .iter()
                    .all(|context| !context.says.is_empty())
                && table.layers.iter().all(|layer| !layer.says.is_empty())
        );
    }
}
