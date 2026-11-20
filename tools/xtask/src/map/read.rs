// SPDX-License-Identifier: Apache-2.0
//! Reads `crates/map.toml` into the types of [`crate::map::table`], each
//! key by the reader, and the whole held together by [`crate::map::check`]:
//! the one entry that gives a map the lint can judge by, or its faults.

use toml::de::{DeTable, DeValue};

use crate::finding::Finding;
use crate::map::check;
use crate::map::reader::Reader;
use crate::map::table::{Lines, Table, fault};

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
