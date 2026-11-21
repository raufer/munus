// SPDX-License-Identifier: Apache-2.0
//! Every crate inherits the workspace's lints (`LINTS-001`).
//!
//! A manifest with no `[lints]` at all is cargo's own warning,
//! `cargo::missing_lints_inheritance`, which `verify` denies. A manifest with
//! a `[lints]` table of its own that does not say `workspace = true` escapes
//! that warning and every lint of the workspace with it; this stage holds it.

use crate::context::Context;
use crate::finding::lints::House;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::rules::crate_folders;
use crate::stage::tool::rust_decision;
use crate::stage::{Decision, Kind, Stage};
use crate::system::System;

/// The id of a crate whose own `[lints]` do not inherit the workspace's.
pub const LINT: House = House::Lints001;

/// The stage that holds every crate to the workspace's lints.
#[derive(Clone, Copy, Debug)]
pub struct Inheritance;

impl Stage for Inheritance {
    fn name(&self) -> &'static str {
        "inheritance"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        rust_decision(context)
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let mut outcome = Outcome::default();
        for folder in crate_folders(context) {
            let manifest = if folder.is_empty() {
                "Cargo.toml".to_owned()
            } else {
                format!("{folder}/Cargo.toml")
            };
            match system.read(&context.root.join(&manifest)) {
                Ok(text) => outcome.findings.extend(escapes(&text).map(|line| {
                    Finding::new(
                        LINT,
                        &manifest,
                        line,
                        "The crate's `[lints]` do not inherit the workspace's, so no lint of the workspace reaches its code.",
                        "Make the crate's `[lints]` table hold `workspace = true` and nothing else.",
                    )
                })),
                Err(why) => outcome.failures.push(ToolFailure::new(
                    "xtask",
                    &format!("The manifest `{manifest}` cannot be read: {why}"),
                    &format!("Make `{manifest}` readable, and run `cargo xtask verify` again."),
                )),
            }
        }
        outcome
    }
}

/// Returns the line of a manifest's own lints when they do not inherit the
/// workspace's: its first `[lints]` or `[lints.<tool>]` table, or a top-level
/// `lints` key. `None` when the manifest inherits them, or names no lints, which
/// cargo's own warning covers.
#[must_use]
pub fn escapes(manifest: &str) -> Option<u32> {
    let mut table = "";
    let mut first = None;
    let mut inherits = false;
    for (index, raw) in manifest.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or_default().trim();
        if line.starts_with('[') {
            table = line.trim_matches(['[', ']']).trim();
        }
        let key = line.split('=').next().unwrap_or_default().trim();
        let names_lints = table == "lints"
            || table.starts_with("lints.")
            || (table.is_empty() && (key == "lints" || key.starts_with("lints.")));
        if !names_lints {
            continue;
        }
        first.get_or_insert(index);
        let flat: String = line.chars().filter(|c| !c.is_whitespace()).collect();
        inherits |= (table == "lints" && flat == "workspace=true")
            || flat == "lints.workspace=true"
            || flat == "lints={workspace=true}";
    }
    first
        .filter(|_| !inherits)
        .map(|index| u32::try_from(index + 1).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::escapes;

    /// A manifest that inherits the workspace's lints passes `LINTS-001`.
    ///
    /// Scenario: three manifests that state `workspace = true` for their lints:
    /// under a table `[lints]`, as a dotted key above `[package]`, and as an
    /// inline table.
    ///
    /// Expected behavior:
    /// - none escapes the workspace's lints.
    #[test]
    fn a_manifest_that_inherits_the_workspace_s_lints_passes() {
        assert_eq!(
            escapes("[package]\nname = \"a\"\n\n[lints]\nworkspace = true\n"),
            None
        );
        assert_eq!(escapes("lints.workspace = true\n[package]\n"), None);
        assert_eq!(escapes("lints = { workspace = true }\n"), None);
    }

    /// A manifest with no `[lints]` is left to cargo's own warning.
    ///
    /// Scenario: a manifest with a `[package]` and no lints.
    ///
    /// Expected behavior:
    /// - it does not escape, as `LINTS-001` reads it.
    #[test]
    fn a_manifest_with_no_lints_is_left_to_cargo_s_own_warning() {
        assert_eq!(escapes("[package]\nname = \"a\"\n"), None);
    }

    /// A table of lints of its own escapes the workspace's lints, at its first
    /// line.
    ///
    /// Scenario: three manifests: one with an empty `[lints]` at line 4; one
    /// with `[lints.clippy]` at line 2 that sets a lint; and one whose
    /// `[lints]` at line 1 holds `workspace = true` only in a comment, with the
    /// key under `[dependencies]`.
    ///
    /// Expected behavior:
    /// - the first escapes at line 4;
    /// - the second escapes at line 2;
    /// - the third escapes at line 1.
    #[test]
    fn a_lints_table_of_its_own_escapes_at_its_first_line() {
        assert_eq!(escapes("[package]\nname = \"a\"\n\n[lints]\n"), Some(4));
        assert_eq!(
            escapes("[package]\n[lints.clippy]\npedantic = \"warn\"\n"),
            Some(2)
        );
        assert_eq!(
            escapes("[lints]\n# workspace = true\n[dependencies]\nworkspace = true\n"),
            Some(1)
        );
    }
}
