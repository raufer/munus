// SPDX-License-Identifier: Apache-2.0
//! The map lint: holds every crate of the workspace to `crates/map.toml`, from
//! what the manifests declare and never from a crate's source.
//!
//! It reads the map ([`table`], checked whole by [`check`]), cargo's own
//! description of the members and of the dependencies each declares, the
//! entries of `members` in the root `Cargo.toml`, and the crates on disk
//! ([`workspace`]). A crate's folder gives its place ([`place`]), and each
//! declared dependency is judged against the places of both crates
//! ([`judge`]):
//!
//! | Id | Rule |
//! |---|---|
//! | `MAP-001` | a crate imports only what its row and its layer may import, and in tests its context's fakes and suites too |
//! | `MAP-002` | every crate sits in a row's folder, a context's crate in a layer, a tool in `tools/` as the map lists it; a crate of the product's package is `munus-` and its folder's name, the program's (`crates/hosts/munus`) `munus` alone, a tool's its folder's name; `members` names each crate once, by its folder; the tools import only what the map lists, and nothing imports them |
//! | `MAP-003` | `connectors` and `cli` never import a context |
//! | `MAP-004` | `kernel` has no dependency at all, in its tests either |
//! | `MAP-005` | `wire` and `cel` import nothing of the workspace |
//! | `MAP-007` | only a host imports `infrastructure`, save the tests that may depend on `store-embedded` |
//! | `MAP-012` | a fake or a suite is only ever a test's dependency, and never that of a crate with an example or a bench, which Cargo gives the tests' dependencies |
//!
//! A crate is named in the map, in its rules and in its findings by its word
//! ([`workspace::word`]): its package's name less `munus-`, which is its
//! folder's name. A dependency is matched to a member by its folder, and by
//! its package's name where its manifest gives a version and no path; each
//! declaration is found at its own line, under its own target table.
//!
//! A map with a fault is a `[map]` finding, and no crate is judged by it.

pub mod check;
pub mod judge;
pub mod place;
mod reader;
pub mod table;
pub mod workspace;

use std::collections::BTreeMap;

use crate::changed::Change;
use crate::context::Context;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::map::judge::Placed;
use crate::map::workspace::Member;
use crate::stage::{Decision, Kind, Stage};
use crate::stages::{CARGO_INSTALL, Tool, cargo};
use crate::system::System;

/// The stage that holds the workspace to its map.
#[derive(Clone, Copy, Debug)]
pub struct Map;

impl Stage for Map {
    fn name(&self) -> &'static str {
        "map"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        match &context.change {
            Change::Unknown(_) => Decision::Run,
            Change::Known { paths, .. } if paths.iter().any(|changed| watched(&changed.path)) => {
                Decision::Run
            }
            Change::Known { .. } => Decision::Skip(
                context
                    .change
                    .untouched("no `Cargo.toml`, not `crates/map.toml`, and no example or bench"),
            ),
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let text = match system.read(&context.root.join(table::PATH)) {
            Ok(text) => text,
            Err(why) => {
                return Outcome::found(vec![table::fault(
                    "",
                    0,
                    &format!("The map cannot be read: {why}"),
                    "Restore `crates/map.toml`, which says what each row, context and layer may import.",
                )]);
            }
        };
        let table = match table::read(&text) {
            Ok(table) => table,
            Err(faults) => return Outcome::found(faults),
        };
        match Workspace::read(context, system) {
            Ok(workspace) => workspace.judged(&table, context, system),
            Err(failed) => failed,
        }
    }
}

/// Returns whether a change to `path` can change the map lint's verdict: a
/// manifest, which declares a crate and its dependencies or moves it; the
/// map; or an example or a bench, which `MAP-007` reads.
#[must_use]
pub fn watched(path: &str) -> bool {
    path == table::PATH
        || path == "Cargo.toml"
        || path.ends_with("/Cargo.toml")
        || ["examples/", "benches/"]
            .iter()
            .any(|folder| path.starts_with(folder) || path.contains(&format!("/{folder}")))
}

/// What the lint reads of the workspace.
struct Workspace {
    members: Vec<Member>,
    entries: Vec<(String, u32)>,
    disk: Vec<String>,
}

impl Workspace {
    /// Reads the members from cargo, the entries of `members`, and the disk.
    fn read(context: &Context, system: &dyn System) -> Result<Self, Outcome> {
        let invocation = cargo(context, &["metadata", "--format-version", "1", "--no-deps"]);
        let output = Tool::new("cargo", CARGO_INSTALL).launch(system, &invocation)?;
        let fix = "Run `cargo metadata --format-version 1 --no-deps` alone, and correct the manifest that it names.";
        if !output.succeeded() {
            let message = format!("`cargo metadata` failed: {}", output.last_words());
            return Err(failed("cargo", &message, fix));
        }
        let members = workspace::members(&output.stdout, &context.root)
            .map_err(|why| failed("cargo", &format!("`cargo metadata` printed {why}"), fix))?;
        let root = system
            .read(&context.root.join("Cargo.toml"))
            .and_then(|manifest| workspace::entries(&manifest))
            .map_err(|why| {
                failed(
                    "xtask",
                    &format!("The root `Cargo.toml` cannot be read: {why}"),
                    "Make the root `Cargo.toml` readable TOML, and run `cargo xtask verify` again.",
                )
            })?;
        Ok(Self {
            members,
            entries: root,
            disk: workspace::on_disk(system, &context.root),
        })
    }

    /// Places every member and judges every dependency it declares.
    fn judged(&self, table: &table::Table, context: &Context, system: &dyn System) -> Outcome {
        let mut outcome = Outcome::found(place::members(&self.entries, &self.disk));
        let mut placed = Vec::new();
        for member in &self.members {
            let (found, misplaced) = place::locate(table, member);
            outcome.findings.extend(misplaced);
            if let Some(place) = found {
                placed.push(Placed { member, place });
            }
        }
        let mut manifests = BTreeMap::new();
        for from in &placed {
            for dependency in &from.member.dependencies {
                let Some(breach) = judge::judge(table, &placed, from, dependency) else {
                    continue;
                };
                let manifest = &from.member.manifest;
                let text = manifests
                    .entry(manifest.clone())
                    .or_insert_with(|| system.read(&context.root.join(manifest)));
                match text {
                    Ok(text) => outcome.findings.push(Finding::new(
                        breach.lint,
                        manifest,
                        workspace::declared_at(text, dependency),
                        &breach.message,
                        &breach.fix,
                    )),
                    Err(why) => outcome.failures.push(ToolFailure::new(
                        "xtask",
                        &format!("The manifest `{manifest}` cannot be read: {why}"),
                        &format!("Make `{manifest}` readable, and run `cargo xtask verify` again."),
                    )),
                }
            }
        }
        outcome
    }
}

fn failed(tool: &str, message: &str, fix: &str) -> Outcome {
    Outcome::failed(ToolFailure::new(tool, message, fix))
}

#[cfg(test)]
mod tests {
    use super::watched;

    #[test]
    fn a_manifest_the_map_an_example_or_a_bench_wakes_the_lint() {
        for path in [
            "Cargo.toml",
            "crates/utils/egress/Cargo.toml",
            "crates/map.toml",
            "crates/contexts/plane/api/api-http/examples/serve.rs",
            "crates/utils/egress/benches/call.rs",
        ] {
            assert!(watched(path), "{path}");
        }
    }

    #[test]
    fn a_source_file_a_hub_or_the_lock_leaves_the_lint_asleep() {
        for path in [
            "crates/utils/egress/src/lib.rs",
            "crates/AGENTS.md",
            "Cargo.lock",
            "tools/xtask/src/map/mod.rs",
        ] {
            assert!(!watched(path), "{path}");
        }
    }
}
