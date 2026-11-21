// SPDX-License-Identifier: Apache-2.0
//! `GUIDE-001`: every link, path, code name and lint id that a hub names
//! resolves, and every hub is reached from the root hub by links.
//!
//! A link is resolved from its hub's folder, as a renderer does; one with a
//! scheme, or to an anchor of its own page, is not checked here. A code span
//! claims a path when it holds a `/` and its first part names a file or a
//! folder at the root or beside the hub, or when it starts `./` or `../`; it
//! is tried beside the hub, then from the root. A code span names code when
//! it is a path of Rust names whose first is a crate of the workspace, such
//! as `cli::run`, `wire::Output::line()` or `munus_wire::Output`: its last name resolves when the
//! crate's sources define an item of that name, wherever it is exported
//! from. A lint id resolves when the tool's sources, `clippy.toml` or the
//! root `Cargo.toml` name it: those are where a lint is held.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::context::Context;
use crate::finding::Finding;
use crate::finding::lints::House;
use crate::map::workspace::word;
use crate::stages::guides::Scope;
use crate::stages::guides::markdown;
use crate::stages::guides::tree::{HUB, Tree, hub_path};
use crate::system::System;

/// The lint's id.
pub const ID: House = House::Guide001;

/// The files outside the tool's sources that hold a lint, from the root.
pub const LINT_FILES: [&str; 2] = ["clippy.toml", "Cargo.toml"];

/// What a span that claims a path never holds.
const NOT_IN_A_PATH: &[char] = &[
    '<', '>', '*', '{', '}', '$', '|', '=', '?', ',', ';', '(', ')', '[', ']', '"', '\'', ':', ' ',
];

/// Returns `GUIDE-001`'s findings over the hubs that `scope` judges;
/// `defined` holds every lint id that a lint's file names.
#[must_use]
pub fn findings(
    tree: &Tree,
    scope: &Scope,
    context: &Context,
    system: &dyn System,
    defined: &BTreeSet<String>,
) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut sources = BTreeMap::new();
    for (folder, text) in tree.hubs.iter().filter(|(folder, _)| scope.covers(folder)) {
        let path = hub_path(folder);
        for (line, target) in markdown::links(text) {
            let Some(resolved) = link(folder, &target) else {
                continue;
            };
            if !tree.exists(context, system, &resolved) {
                found.push(Finding::new(
                    ID,
                    &path,
                    line,
                    &format!("The link `{target}` leads to nothing: no file or folder is at `{resolved}`"),
                    "Point the link at the present path of what it names, or remove the line when the thing is gone",
                ));
            }
        }
        for (line, span) in markdown::spans(text) {
            let candidates = claimed(tree, folder, &span);
            if !candidates.is_empty()
                && !candidates
                    .iter()
                    .any(|candidate| tree.exists(context, system, candidate))
            {
                found.push(Finding::new(
                    ID,
                    &path,
                    line,
                    &format!("The path `{span}` names nothing: no file or folder is at `{}`", candidates.join("` or `")),
                    "Name the present path of what it means, or remove the line when the thing is gone",
                ));
            }
            let Some((home, item)) = code_name(context, &span) else {
                continue;
            };
            let text = sources
                .entry(home.clone())
                .or_insert_with(|| crate_text(tree, context, system, &home));
            if !defines(text, item) {
                found.push(Finding::new(
                    ID,
                    &path,
                    line,
                    &format!("The code name `{span}` names nothing: no source of `{home}/src/` defines `{item}`"),
                    "Name the item as the code now spells it, or remove the line when the thing is gone",
                ));
            }
        }
        for (line, id) in markdown::ids(text) {
            if !defined.contains(&id) {
                found.push(Finding::new(
                    ID,
                    &path,
                    line,
                    &format!("`{id}` names no lint: no source of `tools/xtask/src/`, no `clippy.toml` and no root `Cargo.toml` holds it"),
                    "Name the lint that holds the rule, or remove the id and keep the rule",
                ));
            }
        }
    }
    found.extend(
        unreached(tree)
            .into_iter()
            .filter(|folder| scope.covers(folder))
            .map(|folder| {
                Finding::new(
                    ID,
                    &hub_path(&folder),
                    1,
                    "No chain of links from the root hub reaches this hub, so an agent reading down from the root never meets it",
                    "Link it from the hub of the folder above: in that hub's generated map, which `cargo xtask gen` writes once the map's markers are there, or in its `## Pointers`",
                )
            }),
    );
    found
}

/// Returns the lint ids that `text` names, for the set a hub's ids resolve in.
#[must_use]
pub fn ids(text: &str) -> BTreeSet<String> {
    text.lines().flat_map(markdown::ids_in).collect()
}

/// The folder of the crate that a code span names, and the last name of
/// the span, when the span is a path of Rust names that starts with a crate
/// of the workspace, by its library's name (`munus_wire`) or by its word
/// (`wire`), as the workspace's own code names it.
fn code_name<'s>(context: &Context, span: &'s str) -> Option<(String, &'s str)> {
    let token = span.trim().trim_end_matches("()");
    let names: Vec<&str> = token.split("::").collect();
    let rust = |name: &str| {
        name.chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    let (first, item) = (names.first()?, names.last()?);
    if names.len() < 2 || !names.iter().all(|name| rust(name)) {
        return None;
    }
    context
        .packages
        .iter()
        .find(|package| {
            let names = [package.name.as_str(), word(&package.name)];
            names.iter().any(|name| name.replace('-', "_") == *first)
        })
        .and_then(|package| package.manifest.strip_suffix("/Cargo.toml"))
        .map(|home| (home.to_owned(), *item))
}

/// The text of every Rust file under the crate's `src/`, joined.
fn crate_text(tree: &Tree, context: &Context, system: &dyn System, home: &str) -> String {
    let sources = format!("{home}/src/");
    tree.entries
        .iter()
        .filter(|path| {
            path.starts_with(&sources)
                && Path::new(path.as_str())
                    .extension()
                    .is_some_and(|extension| extension == "rs")
        })
        .filter_map(|path| system.read(&context.root.join(path)).ok())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `text` defines an item named `item`: a function, a type, a
/// trait, a constant, a static, a module or a macro, or a variant.
fn defines(text: &str, item: &str) -> bool {
    const KINDS: [&str; 9] = [
        "fn ",
        "struct ",
        "enum ",
        "trait ",
        "const ",
        "static ",
        "type ",
        "mod ",
        "macro_rules! ",
    ];
    text.lines().map(str::trim_start).any(|line| {
        let unqualified = line
            .trim_start_matches("pub ")
            .trim_start_matches("pub(crate) ");
        let named = |rest: &str| {
            rest.strip_prefix(item).is_some_and(|after| {
                !after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            })
        };
        KINDS.iter().any(|kind| {
            unqualified
                .trim_start_matches("const ")
                .strip_prefix(kind)
                .is_some_and(named)
                || unqualified.strip_prefix(kind).is_some_and(named)
        }) || (item.starts_with(|c: char| c.is_ascii_uppercase())
            && line
                .strip_prefix(item)
                .is_some_and(|after| after.starts_with([',', '(', ' ', '{'])))
    })
}

/// The path from the root that a link of the hub in `folder` names, or
/// `None` when the link is not one this lint checks.
fn link(folder: &str, target: &str) -> Option<String> {
    let file = target.split('#').next().unwrap_or_default();
    if file.is_empty() || target.contains("://") || target.starts_with("mailto:") {
        return None;
    }
    joined(folder, file)
}

/// The paths from the root that a code span of the hub in `folder` may
/// mean, nearest first; empty when the span claims no path.
fn claimed(tree: &Tree, folder: &str, span: &str) -> Vec<String> {
    let token = span.trim().trim_end_matches(['.', ',', ';', ':']);
    if token.is_empty()
        || token.starts_with(['-', '/', '~'])
        || token.starts_with("http")
        || token.contains(NOT_IN_A_PATH)
    {
        return Vec::new();
    }
    if token.starts_with("./") || token.starts_with("../") {
        return joined(folder, token).into_iter().collect();
    }
    let Some((first, _)) = token.split_once('/') else {
        return Vec::new();
    };
    let beside = joined(folder, first).is_some_and(|near| tree.entries.contains(&near));
    if !beside && !tree.entries.contains(first) {
        return Vec::new();
    }
    let mut candidates: Vec<String> = joined(folder, token).into_iter().collect();
    if let Some(rooted) = joined("", token).filter(|rooted| !candidates.contains(rooted)) {
        candidates.push(rooted);
    }
    candidates
}

/// `path` read from the hub in `folder`, from the root, its `.` and `..`
/// resolved; `None` when it leaves the repository.
fn joined(folder: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    let folder_like = path.ends_with('/');
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    let mut out = parts.join("/");
    if folder_like && !out.is_empty() {
        out.push('/');
    }
    Some(out)
}

/// The folders of the hubs that no chain of links from the root hub reaches.
fn unreached(tree: &Tree) -> Vec<String> {
    if !tree.hubs.contains_key("") {
        return Vec::new();
    }
    let mut reached = BTreeSet::from([String::new()]);
    let mut next = vec![String::new()];
    while let Some(folder) = next.pop() {
        let Some(text) = tree.hubs.get(&folder) else {
            continue;
        };
        for (_, target) in markdown::links(text) {
            let Some(path) = link(&folder, &target) else {
                continue;
            };
            let to = if path == HUB {
                Some(String::new())
            } else {
                path.strip_suffix(&format!("/{HUB}")).map(str::to_owned)
            };
            if let Some(to) = to.filter(|to| tree.hubs.contains_key(to) && !reached.contains(to)) {
                reached.insert(to.clone());
                next.push(to);
            }
        }
    }
    tree.hubs
        .keys()
        .filter(|folder| !reached.contains(*folder))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{claimed, defines, joined, link};

    /// An item is defined by its keyword, or as a variant.
    ///
    /// Scenario: a text that defines a function `run`, a constant
    /// `SHARED_REASONS`, a struct `SystemClock`, and the variants `TimedOut`
    /// and `Usage`, and binds a variable `run_it`.
    ///
    /// Expected behavior:
    /// - `run`, `SHARED_REASONS`, `SystemClock`, `TimedOut` and `Usage` are
    ///   each defined;
    /// - `ru`, `run_it`, `System` and `answer` are not.
    #[test]
    fn an_item_is_defined_by_its_keyword_or_as_a_variant() {
        let text = "pub fn run(x: u8) {}\npub(crate) const SHARED_REASONS: [u8; 0] = [];\npub struct SystemClock;\n    TimedOut,\n    Usage(String),\nlet run_it = 1;\n";

        for item in ["run", "SHARED_REASONS", "SystemClock", "TimedOut", "Usage"] {
            assert!(defines(text, item), "{item}");
        }
        for item in ["ru", "run_it", "System", "answer"] {
            assert!(!defines(text, item), "{item}");
        }
    }
    use crate::stages::guides::tree::Tree;

    /// A path in a hub is read from the hub's folder, and never leaves the
    /// repository.
    ///
    /// Scenario: paths written in the hubs of `site`, `crates/cli`, the root
    /// and `tools`, one of them climbing out of the root; and links of the hub
    /// of `docs` to a page's anchor, to an anchor alone, and of the root's hub
    /// to a page on the web.
    ///
    /// Expected behavior:
    /// - `../docs` from `site` is `docs`, and `../wire/AGENTS.md` from
    ///   `crates/cli` is `crates/wire/AGENTS.md`;
    /// - `../app` from the root leaves the repository, and is no path;
    /// - `xtask/src/` from `tools` is `tools/xtask/src/`;
    /// - the link to a page's anchor names `docs/spec/kernel.md`;
    /// - the link to an anchor alone and the link to the web name no path.
    #[test]
    fn a_path_is_read_from_the_hub_s_folder_and_never_leaves_the_repository() {
        assert_eq!(joined("site", "../docs"), Some("docs".to_owned()));
        assert_eq!(
            joined("crates/cli", "../wire/AGENTS.md"),
            Some("crates/wire/AGENTS.md".to_owned())
        );
        assert_eq!(joined("", "../app"), None);
        assert_eq!(
            joined("tools", "xtask/src/"),
            Some("tools/xtask/src/".to_owned())
        );
        assert_eq!(
            link("docs", "spec/kernel.md#words"),
            Some("docs/spec/kernel.md".to_owned())
        );
        assert_eq!(link("docs", "#words"), None);
        assert_eq!(link("", "https://example.com/x"), None);
    }

    /// A code span claims a path when its first part is at the root or beside
    /// the hub.
    ///
    /// Scenario: a tree that holds `crates`, `crates/cli`, `crates/cli/cli` and
    /// `docs`; three spans: one in the hub of `crates/cli` whose first part is
    /// beside it, one in the hub of `site` whose first part is at the root and
    /// that ends with a full stop, and a path that climbs from `site`; and
    /// spans of prose in the hub of `docs`: a path whose first part is nowhere,
    /// a command, a placeholder, a call, a path from `/`, a file name alone and
    /// an option.
    ///
    /// Expected behavior:
    /// - `cli/src/write.rs` from `crates/cli` claims
    ///   `crates/cli/cli/src/write.rs`, then `cli/src/write.rs`;
    /// - `docs/spec/kernel.md.` from `site` claims `site/docs/spec/kernel.md`,
    ///   then `docs/spec/kernel.md`;
    /// - `../docs` from `site` claims `docs` alone;
    /// - each span of prose claims no path.
    #[test]
    fn a_span_claims_a_path_when_its_first_part_is_at_the_root_or_beside_the_hub() {
        let mut tree = Tree::default();
        for entry in ["crates", "crates/cli", "crates/cli/cli", "docs"] {
            tree.entries.insert(entry.to_owned());
        }

        assert_eq!(
            claimed(&tree, "crates/cli", "cli/src/write.rs"),
            ["crates/cli/cli/src/write.rs", "cli/src/write.rs"]
        );
        assert_eq!(
            claimed(&tree, "site", "docs/spec/kernel.md."),
            ["site/docs/spec/kernel.md", "docs/spec/kernel.md"]
        );
        assert_eq!(claimed(&tree, "site", "../docs"), ["docs"]);
        for prose in [
            "x/index.md",
            "cargo xtask verify",
            "schemas/<shape>.v1.json",
            "Output::line()",
            "/x/",
            "Cargo.toml",
            "--name=value",
        ] {
            assert_eq!(
                claimed(&tree, "docs", prose),
                Vec::<String>::new(),
                "{prose}"
            );
        }
    }
}
