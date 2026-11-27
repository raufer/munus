// SPDX-License-Identifier: Apache-2.0
//! The tree as the lints and the generator read it: every hub on disk, every
//! path, the workspace's crates, where a hub is required, the source of
//! each unit's own line, and each skill's index.
//!
//! The hubs are found by one walk from the root, which leaves out a folder
//! whose name starts with `.`, `target`, `node_modules`, `__pycache__` and
//! the build output. A unit's own line is a crate's first `//!` line, from
//! `src/lib.rs` or else `src/main.rs`; a folder inside a crate's, from its
//! `mod.rs` or else the file beside it of its name; and a row's, a
//! context's or a layer's `says` line in `crates/map.toml`.
//!
//! The skills are read by name, from the one folder [`SKILLS`]: the walk
//! enters no folder whose name starts with `.`, and one that did would meet
//! each skill a second time through the link `.claude/skills`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::context::Context;
use crate::finding::ToolFailure;
use crate::map::table::{self, Holds};
use crate::stages::guides::class::{self, Class, within};
use crate::system::System;

/// A hub's file name.
pub const HUB: &str = "AGENTS.md";

/// The folder of the skills, from the root: each folder in it is a skill.
pub const SKILLS: &str = ".agents/skills";

/// The file name of a skill's index.
pub const INDEX: &str = "SKILL.md";

/// The folders the walk never enters, beside those whose name starts with `.`.
const SKIPPED: [&str; 3] = ["target", "node_modules", "__pycache__"];

/// Names where a unit's own line comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The first `//!` line of a file, from the root; `None` when the file
    /// has none or cannot be read.
    Doc {
        /// The file, from the root.
        file: String,
        /// Its first doc line.
        line: Option<String>,
    },
    /// A `says` line of the map.
    Says(String),
}

impl Source {
    /// Returns the line, when there is one.
    #[must_use]
    pub fn line(&self) -> Option<&str> {
        match self {
            Self::Doc { line, .. } => line.as_deref(),
            Self::Says(line) => Some(line),
        }
    }
}

/// Holds what the lints and the generator read of the tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tree {
    /// Each hub's text, by its folder from the root, `""` for the root.
    pub hubs: BTreeMap<String, String>,
    /// Every file and folder the walk met, from the root.
    pub entries: BTreeSet<String>,
    /// The folder of each crate of the workspace, from the root.
    pub crates: Vec<String>,
    /// Every folder where the rule requires a hub.
    pub required: BTreeSet<String>,
    /// The source of each unit's own line, by its folder.
    pub sources: BTreeMap<String, Source>,
    /// The place of each row, context and layer in the map's lists.
    pub rank: BTreeMap<String, usize>,
    /// Each skill's index, by the skill's folder from the root; `None` for
    /// a folder that holds no index.
    pub skills: BTreeMap<String, Option<String>>,
}

impl Tree {
    /// Reads the tree of the repository that `context` describes.
    ///
    /// # Errors
    ///
    /// Returns this tool's failure when a hub cannot be read, or when the
    /// map, which gives the rows', contexts' and layers' lines, has a fault.
    pub fn read(context: &Context, system: &dyn System) -> Result<Self, ToolFailure> {
        let mut tree = Self::default();
        walk(system, context, &context.root, "", &mut tree.entries);
        for path in &tree.entries {
            let Some(folder) = hub_folder(path) else {
                continue;
            };
            let text = system
                .read(&context.root.join(path))
                .map_err(|why| unreadable(path, &why))?;
            tree.hubs.insert(folder.to_owned(), text);
        }
        tree.crates = context
            .packages
            .iter()
            .filter_map(|package| package.manifest.strip_suffix("/Cargo.toml"))
            .map(str::to_owned)
            .collect();
        // Every folder that holds anything is the parent of an entry.
        let folders: BTreeSet<String> = tree
            .entries
            .iter()
            .filter_map(|path| path.rsplit_once('/').map(|(folder, _)| folder.to_owned()))
            .collect();
        tree.required = class::required(&tree.crates, &folders);
        tree.read_map(context, system)?;
        tree.read_docs(context, system);
        tree.read_skills(context, system);
        Ok(tree)
    }

    /// Returns the class of the hub in `folder`.
    #[must_use]
    pub fn class(&self, folder: &str) -> Option<Class> {
        class::class(folder, &self.crates)
    }

    /// Returns every folder that holds a hub or is required to: the places.
    #[must_use]
    pub fn places(&self) -> BTreeSet<String> {
        self.hubs
            .keys()
            .filter(|folder| self.class(folder).is_some())
            .chain(&self.required)
            .cloned()
            .collect()
    }

    /// Returns the places and crates whose nearest such folder above is
    /// `folder`, in the map's order: rows, contexts and layers as the map
    /// lists them, then by path.
    #[must_use]
    pub fn children(&self, folder: &str) -> Vec<String> {
        let mut units = self.places();
        units.extend(self.crates.iter().cloned());
        let mut found: Vec<String> = units
            .iter()
            .filter(|unit| unit.as_str() != folder && (folder.is_empty() || within(unit, folder)))
            .filter(|unit| {
                units
                    .iter()
                    .filter(|other| other != unit && within(unit, other))
                    .max_by_key(|other| other.len())
                    .map_or(folder.is_empty(), |nearest| nearest == folder)
            })
            .cloned()
            .collect();
        found.sort_by_key(|unit| {
            (
                self.rank.get(unit).copied().unwrap_or(usize::MAX),
                unit.clone(),
            )
        });
        found
    }

    /// Returns the places on the way to `folder`, the root first: the root,
    /// each place above it, and `folder` itself when it is one.
    #[must_use]
    pub fn chain(&self, folder: &str) -> Vec<String> {
        let places = self.places();
        let mut chain = vec![String::new()];
        let mut at = String::new();
        for part in folder.split('/').filter(|part| !part.is_empty()) {
            if !at.is_empty() {
                at.push('/');
            }
            at.push_str(part);
            if places.contains(&at) {
                chain.push(at.clone());
            }
        }
        chain
    }

    /// Returns whether `path`, from the root, is a file or folder of the
    /// tree: one the walk met, or one the system can read or list.
    #[must_use]
    pub fn exists(&self, context: &Context, system: &dyn System, path: &str) -> bool {
        let path = path.trim_end_matches('/');
        path.is_empty()
            || self.entries.contains(path)
            || system.read(&context.root.join(path)).is_ok()
            || !system.list(&context.root.join(path)).is_empty()
    }

    /// Reads the rows', contexts' and layers' lines and places from the map.
    fn read_map(&mut self, context: &Context, system: &dyn System) -> Result<(), ToolFailure> {
        let text = system
            .read(&context.root.join(table::PATH))
            .map_err(|why| unreadable(table::PATH, &why))?;
        let map = crate::map::read::read(&text).map_err(|_| {
            ToolFailure::new(
                "xtask",
                &format!("The map `{}` has a fault, so the rows', contexts' and layers' lines of the hubs are unknown, and no hub was judged", table::PATH),
                "Correct the `[map]` findings, and run `cargo xtask verify` again",
            )
        })?;
        for (rank, row) in map.rows.iter().enumerate() {
            let folder = format!("crates/{}", row.name);
            self.sources
                .insert(folder.clone(), Source::Says(row.says.clone()));
            self.rank.insert(folder.clone(), rank);
            if row.holds != Holds::Contexts {
                continue;
            }
            for (rank, held) in map.contexts.iter().enumerate() {
                let inner = format!("{folder}/{}", held.name);
                self.sources
                    .insert(inner.clone(), Source::Says(held.says.clone()));
                self.rank.insert(inner.clone(), rank);
                for (rank, layer) in map.layers.iter().enumerate() {
                    let deeper = format!("{inner}/{}", layer.name);
                    self.sources
                        .insert(deeper.clone(), Source::Says(layer.says.clone()));
                    self.rank.insert(deeper, rank);
                }
            }
        }
        Ok(())
    }

    /// Reads the first doc line of each crate, and of each folder inside a
    /// crate that holds a hub.
    fn read_docs(&mut self, context: &Context, system: &dyn System) {
        let inside: Vec<String> = self
            .hubs
            .keys()
            .filter(|folder| {
                self.crates
                    .iter()
                    .any(|home| within(folder, home) && home != *folder)
            })
            .cloned()
            .collect();
        let units = self
            .crates
            .iter()
            .map(|home| {
                (
                    home.clone(),
                    vec![format!("{home}/src/lib.rs"), format!("{home}/src/main.rs")],
                )
            })
            .chain(inside.into_iter().map(|folder| {
                let files = vec![format!("{folder}/mod.rs"), format!("{folder}.rs")];
                (folder, files)
            }));
        let units: Vec<(String, Vec<String>)> = units.collect();
        for (folder, files) in units {
            let read = files.iter().find_map(|file| {
                system
                    .read(&context.root.join(file))
                    .ok()
                    .map(|text| (file, text))
            });
            let source = match read {
                Some((file, text)) => Source::Doc {
                    file: file.clone(),
                    line: first_doc_line(&text),
                },
                None => Source::Doc {
                    file: files.first().cloned().unwrap_or_default(),
                    line: None,
                },
            };
            self.sources.insert(folder, source);
        }
    }

    /// Reads the index of each folder under [`SKILLS`].
    fn read_skills(&mut self, context: &Context, system: &dyn System) {
        for folder in system.list(&context.root.join(SKILLS)) {
            // Only a folder lists anything, so a file beside the skills is
            // no skill.
            if system.list(&folder).is_empty() {
                continue;
            }
            let Some(name) = folder.file_name() else {
                continue;
            };
            self.skills.insert(
                format!("{SKILLS}/{}", name.to_string_lossy()),
                system.read(&folder.join(INDEX)).ok(),
            );
        }
    }
}

/// Returns the first `//!` line of a Rust file, without its marker; `None`
/// when the file has none, or its first is empty.
#[must_use]
pub fn first_doc_line(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim_start)
        .find_map(|line| line.strip_prefix("//!"))
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
}

/// Returns the hub's path in `folder`, from the root.
#[must_use]
pub fn hub_path(folder: &str) -> String {
    if folder.is_empty() {
        HUB.to_owned()
    } else {
        format!("{folder}/{HUB}")
    }
}

/// Returns the path of the index of the skill in `folder`, from the root.
#[must_use]
pub fn index_path(folder: &str) -> String {
    format!("{folder}/{INDEX}")
}

/// Returns the folder of `path` when it is a hub.
fn hub_folder(path: &str) -> Option<&str> {
    if path == HUB {
        return Some("");
    }
    path.strip_suffix(HUB)?.strip_suffix('/')
}

/// Adds every path under `folder` to `entries`, from the root.
fn walk(
    system: &dyn System,
    context: &Context,
    root: &Path,
    folder: &str,
    entries: &mut BTreeSet<String>,
) {
    let here = if folder.is_empty() {
        root.to_path_buf()
    } else {
        root.join(folder)
    };
    for path in system.list(&here) {
        if path == context.target {
            continue;
        }
        let Some(name) = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        if name.starts_with('.') || SKIPPED.contains(&name.as_str()) {
            continue;
        }
        let inner = if folder.is_empty() {
            name
        } else {
            format!("{folder}/{name}")
        };
        entries.insert(inner.clone());
        walk(system, context, root, &inner, entries);
    }
}

/// This tool's failure for a file it cannot read.
fn unreadable(path: &str, why: &str) -> ToolFailure {
    ToolFailure::new(
        "xtask",
        &format!("The file `{path}` cannot be read: {why}"),
        &format!("Make `{path}` readable, and run `cargo xtask verify` again"),
    )
}

#[cfg(test)]
mod tests {
    use super::{Tree, first_doc_line, hub_path};

    fn tree() -> Tree {
        let mut tree = Tree {
            crates: ["crates/wire", "crates/cli/cli", "tools/xtask"]
                .map(str::to_owned)
                .to_vec(),
            ..Tree::default()
        };
        for folder in [
            "",
            "crates",
            "crates/cli",
            "crates/cli/cli",
            "crates/wire",
            "tools",
        ] {
            tree.hubs.insert(folder.to_owned(), String::new());
        }
        tree.rank.insert("crates/cli".to_owned(), 2);
        tree.rank.insert("crates/wire".to_owned(), 5);
        tree
    }

    /// A file's first doc line is the first line of its module's docs.
    ///
    /// Scenario: three texts: a licence line, then a module's doc of a first
    /// line and more; a module's doc whose first line is empty; and code with
    /// no doc.
    ///
    /// Expected behavior:
    /// - the first text's line is `Reads a thing.`;
    /// - the doc whose first line is empty has none;
    /// - the code with no doc has none.
    #[test]
    fn a_first_doc_line_is_the_first_line_of_the_module_s_docs() {
        assert_eq!(
            first_doc_line("// A licence line.\n//! Reads a thing.\n//!\n//! More.\n"),
            Some("Reads a thing.".to_owned())
        );
        assert_eq!(first_doc_line("//!\n//! Late.\n"), None);
        assert_eq!(first_doc_line("fn main() {}\n"), None);
    }

    /// Each unit is the child of the nearest place above it, in the map's
    /// order.
    ///
    /// Scenario: a tree of the crates `wire`, `cli` under `crates/cli`, and the
    /// tool `xtask`, with hubs at the root, `crates`, `crates/cli`,
    /// `crates/cli/cli`, `crates/wire` and `tools`, and the row `crates/cli`
    /// ranked before `crates/wire`.
    ///
    /// Expected behavior:
    /// - the root's children are `crates` and `tools`;
    /// - the children of `crates` are `crates/cli` and `crates/wire`, in their
    ///   rank;
    /// - the child of `crates/cli` is `crates/cli/cli`;
    /// - the child of `tools` is `tools/xtask`;
    /// - `crates/wire` has no child.
    #[test]
    fn each_unit_is_the_child_of_the_nearest_place_above_it_in_the_map_s_order() {
        let tree = tree();

        assert_eq!(tree.children(""), ["crates", "tools"]);
        assert_eq!(tree.children("crates"), ["crates/cli", "crates/wire"]);
        assert_eq!(tree.children("crates/cli"), ["crates/cli/cli"]);
        assert_eq!(tree.children("tools"), ["tools/xtask"]);
        assert_eq!(tree.children("crates/wire"), Vec::<String>::new());
    }

    /// A chain is the root and each place down to the folder.
    ///
    /// Scenario: the same tree, and the chain to `crates/cli/cli`; the hubs of
    /// the root and of `crates/cli`.
    ///
    /// Expected behavior:
    /// - the chain is the root, `crates`, `crates/cli` and `crates/cli/cli`;
    /// - the root's hub is `AGENTS.md`;
    /// - the hub of `crates/cli` is `crates/cli/AGENTS.md`.
    #[test]
    fn a_chain_is_the_root_and_each_place_down_to_the_folder() {
        assert_eq!(
            tree().chain("crates/cli/cli"),
            ["", "crates", "crates/cli", "crates/cli/cli"]
        );
        assert_eq!(hub_path(""), "AGENTS.md");
        assert_eq!(hub_path("crates/cli"), "crates/cli/AGENTS.md");
    }
}
