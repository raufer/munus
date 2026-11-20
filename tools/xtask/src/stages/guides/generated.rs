// SPDX-License-Identifier: Apache-2.0
//! The one way a hub's generated lines are written: its first line, between
//! the markers of a `line` block, and its map, between those of a `map`
//! block. `cargo xtask gen` writes them through the example `hubs`, and the
//! stage `gen` finds a stale one; the lints read the same rendering.
//!
//! A hub's first line is its unit's own line ([`Source`]). Its map holds one
//! line for each child, the places and crates whose nearest such folder above
//! is the hub's: ``- [`<child>/`](<child>/AGENTS.md): <line>``, linking the
//! child's hub where it has one, and taking the child's own line, or else the
//! first line of its hub, with its first letter made small where it opens a
//! word of small letters. Hand text stands outside the markers.

use crate::stages::guides::markdown::{self, LINE, MAP};
use crate::stages::guides::tree::{HUB, Source, Tree};

/// Returns the first line of the hub in `folder` as its unit gives it:
/// `None` when the unit has no line of its own and the line is hand text,
/// and an empty list when its source holds no line.
#[must_use]
pub fn first_line(tree: &Tree, folder: &str) -> Option<Vec<String>> {
    tree.sources
        .get(folder)
        .map(|source| source.line().map(str::to_owned).into_iter().collect())
}

/// Returns the lines of the map of the hub in `folder`, one for each child.
#[must_use]
pub fn map(tree: &Tree, folder: &str) -> Vec<String> {
    tree.children(folder)
        .iter()
        .map(|child| {
            let name = if folder.is_empty() {
                child.as_str()
            } else {
                child
                    .strip_prefix(folder)
                    .and_then(|rest| rest.strip_prefix('/'))
                    .unwrap_or(child)
            };
            let shown = if tree.hubs.contains_key(child) {
                format!("- [`{name}/`]({name}/{HUB})")
            } else {
                format!("- `{name}/`")
            };
            let line = tree
                .sources
                .get(child)
                .and_then(Source::line)
                .or_else(|| hub_line(tree, child));
            match line {
                Some(line) => format!("{shown}: {}", small(line)),
                None => shown,
            }
        })
        .collect()
}

/// Returns the hub in `folder` with its generated lines as the tree gives
/// them, or `None` when they already are. A block is rewritten only where
/// the hub has something to put in it and the block closes; anything else
/// is the lints' to report.
#[must_use]
pub fn regenerated(tree: &Tree, folder: &str) -> Option<String> {
    let text = tree.hubs.get(folder)?;
    let mut now = text.clone();
    if let Some(line) = first_line(tree, folder) {
        now = markdown::rewritten(&now, LINE, &line).unwrap_or(now);
    }
    let lines = map(tree, folder);
    if !lines.is_empty() {
        now = markdown::rewritten(&now, MAP, &lines).unwrap_or(now);
    }
    (now != *text).then_some(now)
}

/// Returns each hub with a class whose generated lines are stale, by its
/// folder, with its text as `cargo xtask gen` writes it.
#[must_use]
pub fn stale(tree: &Tree) -> Vec<(String, String)> {
    tree.hubs
        .keys()
        .filter(|folder| tree.class(folder).is_some())
        .filter_map(|folder| regenerated(tree, folder).map(|text| (folder.clone(), text)))
        .collect()
}

/// The first line of the hub in `folder` that is not a marker of a block.
fn hub_line<'t>(tree: &'t Tree, folder: &str) -> Option<&'t str> {
    tree.hubs
        .get(folder)?
        .lines()
        .find(|line| !line.starts_with("<!--"))
        .filter(|line| !line.trim().is_empty())
}

/// `line` with its first letter made small where it opens a word of small
/// letters, so that it reads after a colon: `The x` gives `the x`, `A y`
/// gives `a y`, and `API` stays.
fn small(line: &str) -> String {
    let mut chars = line.chars();
    let (Some(first), second) = (chars.next(), line.chars().nth(1)) else {
        return line.to_owned();
    };
    if second.is_some_and(|c| c.is_uppercase() || c.is_ascii_digit()) {
        return line.to_owned();
    }
    first.to_lowercase().chain(chars).collect()
}

#[cfg(test)]
mod tests {
    use super::{first_line, map, regenerated, small};
    use crate::stages::guides::tree::{Source, Tree};

    fn tree() -> Tree {
        let mut tree = Tree {
            crates: ["crates/wire", "crates/cli/cli", "tools/xtask"]
                .map(str::to_owned)
                .to_vec(),
            ..Tree::default()
        };
        let hubs = [
            (
                "",
                "Root.\n\n## Map\n\n<!-- begin generated map -->\n- old\n<!-- end generated map -->\n",
            ),
            ("crates", "The Rust workspace: every crate.\n"),
            (
                "crates/cli",
                "<!-- begin generated line -->\nOld.\n<!-- end generated line -->\nThe row.\n",
            ),
            ("crates/wire", "Wire.\n"),
            ("tools", "The tools.\n"),
        ];
        for (folder, text) in hubs {
            tree.hubs.insert(folder.to_owned(), text.to_owned());
        }
        tree.sources.insert(
            "crates/cli".to_owned(),
            Source::Says("What speaks only the wire.".to_owned()),
        );
        tree.sources.insert(
            "crates/wire".to_owned(),
            Source::Doc {
                file: "crates/wire/src/lib.rs".to_owned(),
                line: Some("The published language.".to_owned()),
            },
        );
        tree.sources.insert(
            "crates/cli/cli".to_owned(),
            Source::Doc {
                file: "crates/cli/cli/src/lib.rs".to_owned(),
                line: None,
            },
        );
        tree.rank.insert("crates/cli".to_owned(), 2);
        tree.rank.insert("crates/wire".to_owned(), 5);
        tree
    }

    #[test]
    fn a_map_line_links_a_child_s_hub_and_takes_its_own_line_or_its_hub_s() {
        let tree = tree();

        assert_eq!(
            map(&tree, ""),
            [
                "- [`crates/`](crates/AGENTS.md): the Rust workspace: every crate.",
                "- [`tools/`](tools/AGENTS.md): the tools.",
            ]
        );
        assert_eq!(
            map(&tree, "crates"),
            [
                "- [`cli/`](cli/AGENTS.md): what speaks only the wire.",
                "- [`wire/`](wire/AGENTS.md): the published language.",
            ]
        );
        assert_eq!(map(&tree, "crates/cli"), ["- `cli/`"]);
        assert_eq!(map(&tree, "tools"), ["- `xtask/`"]);
    }

    #[test]
    fn a_hub_s_first_line_is_its_unit_s_line_and_hand_text_has_none() {
        let tree = tree();

        assert_eq!(
            first_line(&tree, "crates/cli"),
            Some(vec!["What speaks only the wire.".to_owned()])
        );
        assert_eq!(first_line(&tree, "crates/cli/cli"), Some(Vec::new()));
        assert_eq!(first_line(&tree, "crates"), None);
    }

    #[test]
    fn only_the_blocks_are_rewritten() {
        let tree = tree();

        assert_eq!(
            regenerated(&tree, "crates/cli").as_deref(),
            Some(
                "<!-- begin generated line -->\nWhat speaks only the wire.\n<!-- end generated line -->\nThe row.\n"
            )
        );
        assert_eq!(
            regenerated(&tree, "").as_deref(),
            Some(
                "Root.\n\n## Map\n\n<!-- begin generated map -->\n- [`crates/`](crates/AGENTS.md): the Rust workspace: every crate.\n- [`tools/`](tools/AGENTS.md): the tools.\n<!-- end generated map -->\n"
            )
        );
        assert_eq!(regenerated(&tree, "crates"), None);
    }

    #[test]
    fn a_first_letter_is_made_small_only_where_it_opens_a_word_of_small_letters() {
        assert_eq!(small("The program"), "the program");
        assert_eq!(small("A reference"), "a reference");
        assert_eq!(small("API calls"), "API calls");
        assert_eq!(small("A2A's metadata"), "A2A's metadata");
        assert_eq!(small("`xtask` runs"), "`xtask` runs");
    }
}
