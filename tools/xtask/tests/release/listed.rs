// SPDX-License-Identifier: Apache-2.0
//! What the release's fixtures list, read from them with `toml` as a reader
//! of the files would, and never through a function of the stage, since an
//! expectation that the code under test computed proves nothing: the home's
//! two lists of crates, and the root manifest's requirements by path, in the
//! root's order. So a crate added to the tree is one word of the home and no
//! line of a test.

use toml::de::{DeTable, DeValue};

/// A requirement by path of the root manifest's `[workspace.dependencies]`.
pub(crate) struct Required {
    /// The crate it names: its `package`, else its key.
    pub(crate) name: String,
    /// The folder it names, from the root.
    pub(crate) path: String,
    /// The line of its key in the root manifest, counted from 1.
    pub(crate) line: usize,
}

/// The crates that the home's list `list` names, `stable-crates` or
/// `internal-crates`, in its order; none when the home holds no such list.
pub(crate) fn listed(home: &str, list: &str) -> Vec<String> {
    let Ok(document) = DeTable::parse(home) else {
        return Vec::new();
    };
    let Some(DeValue::Array(names)) = document.get_ref().get(list).map(toml::Spanned::get_ref)
    else {
        return Vec::new();
    };
    names
        .iter()
        .filter_map(|name| name.get_ref().as_str().map(str::to_owned))
        .collect()
}

/// The root manifest's requirements by path, in the root's order.
pub(crate) fn required(root: &str) -> Vec<Required> {
    let Ok(document) = DeTable::parse(root) else {
        return Vec::new();
    };
    let entries = document
        .get_ref()
        .get("workspace")
        .and_then(|value| value.get_ref().as_table())
        .and_then(|table| table.get("dependencies"))
        .and_then(|value| value.get_ref().as_table());
    let mut found: Vec<Required> = entries
        .into_iter()
        .flatten()
        .filter_map(|(key, entry)| {
            let entry = entry.get_ref().as_table()?;
            let path = entry.get("path")?.get_ref().as_str()?.to_owned();
            let name = entry
                .get("package")
                .and_then(|value| value.get_ref().as_str())
                .map_or_else(|| key.get_ref().to_string(), str::to_owned);
            let line = root
                .get(..key.span().start)
                .map_or(0, |before| before.matches('\n').count())
                + 1;
            Some(Required { name, path, line })
        })
        .collect();
    found.sort_by_key(|required| required.line);
    found
}
