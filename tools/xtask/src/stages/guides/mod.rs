// SPDX-License-Identifier: Apache-2.0
//! The lints on the hubs, the `AGENTS.md` files that an agent reads from the
//! root down to where it works: the stage `guides` of `verify` ([`Guides`]).
//!
//! The hubs, the crates and where a hub is required are read once
//! ([`tree`]); the classes and their allowances are [`class`]'s list. A hub's
//! generated first line and map are written by [`generated`], which the
//! example `hubs` runs for `cargo xtask gen`, so that a stale one is the
//! stage `gen`'s `[gen]`.
//!
//! | Id | Rule |
//! |---|---|
//! | `GUIDE-001` | every link, path and lint id a hub names resolves, and every hub is reached from the root hub by links ([`claims`]) |
//! | `GUIDE-002` | each hub within its class's lines and tokens, 2% under them when the change grew it; the allowances along every chain within 7,800 tokens; a chain's hubs within 32 KiB ([`budget`]) |
//! | `GUIDE-003` | every required hub exists and every hub has a class; the header, and the fixed sections in their order; `## Language` where the class requires it alone; the generated first line and map present, placed and closed, each line with its source ([`shape`]) |
//!
//! The stage runs for a change that touches a hub, `crates/map.toml`, a
//! manifest, which adds or moves a crate, a file that holds a lint, or the
//! lints themselves, and for a change that deletes a file, which a hub may
//! name. A crate's first doc line, the other source of a hub's generated
//! lines, wakes the stage `gen`, which finds the hub stale, and its absence
//! is the compiler's `missing_docs`. It judges the hubs that
//! own a changed path, those of its folder and of each folder above it, and
//! the hubs required there ([`Scope`]); every hub when the changed set is
//! unknown.

pub mod budget;
pub mod claims;
pub mod class;
pub mod generated;
pub mod markdown;
pub mod shape;
pub mod tree;

use std::collections::BTreeSet;

use crate::context::{Change, Changed, Context, NO_COMMIT};
use crate::finding::{Outcome, ToolFailure};
use crate::known::branch;
use crate::map::table;
use crate::stage::{Decision, Kind, Stage};
use crate::stages::guides::tree::{HUB, Tree, hub_path};
use crate::system::System;

/// The stage that holds every hub true and within its allowance.
#[derive(Clone, Copy, Debug)]
pub struct Guides;

impl Stage for Guides {
    fn name(&self) -> &'static str {
        "guides"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        match &context.change {
            Change::Unknown(_) => Decision::Run,
            Change::Known { paths, .. }
                if paths.iter().any(|changed| watched(changed, &context.home)) =>
            {
                Decision::Run
            }
            Change::Known { .. } => Decision::Skip(context.change.untouched(
                "no hub, not `crates/map.toml`, no manifest, no file that holds a lint and not the lints, and deletes nothing",
            )),
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let tree = match Tree::read(context, system) {
            Ok(tree) => tree,
            Err(failed) => return Outcome::failed(failed),
        };
        let mut outcome = Outcome::default();
        let grown = grown(&tree, context, system).unwrap_or_else(|failed| {
            outcome.failures.push(failed);
            BTreeSet::new()
        });
        let scope = Scope::of(&context.change);
        let defined = defined(&tree, context, system);
        outcome
            .findings
            .extend(claims::findings(&tree, &scope, context, system, &defined));
        outcome
            .findings
            .extend(budget::findings(&tree, &scope, &grown));
        outcome.findings.extend(shape::findings(&tree, &scope));
        outcome
    }

    fn detail(&self, context: &Context) -> Option<String> {
        Some(match &context.change {
            Change::Unknown(_) => "The changed set is unknown, so it judged every hub.".to_owned(),
            Change::Known { from, .. } if from == NO_COMMIT => {
                "The repository holds no commit, so it judged every hub.".to_owned()
            }
            Change::Known { .. } => {
                "It judged the hubs above each changed path, and the hubs required there."
                    .to_owned()
            }
        })
    }
}

/// Names the hubs that a run judges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Every hub: the changed set is unknown, or the repository holds no
    /// commit.
    All,
    /// The hubs of these folders, from the root: each changed path's folder
    /// and every folder above it.
    Owners(BTreeSet<String>),
}

impl Scope {
    /// Returns the scope of a change. A deleted path counts as a change to
    /// the hubs above it.
    #[must_use]
    pub fn of(change: &Change) -> Self {
        let Change::Known { paths, from, .. } = change else {
            return Self::All;
        };
        if from == NO_COMMIT {
            return Self::All;
        }
        let mut owners = BTreeSet::from([String::new()]);
        for changed in paths {
            let mut folder = changed
                .path
                .rsplit_once('/')
                .map_or("", |(folder, _)| folder);
            while !folder.is_empty() {
                owners.insert(folder.to_owned());
                folder = folder.rsplit_once('/').map_or("", |(above, _)| above);
            }
        }
        Self::Owners(owners)
    }

    /// Returns whether the run judges the hub in `folder`.
    #[must_use]
    pub fn covers(&self, folder: &str) -> bool {
        match self {
            Self::All => true,
            Self::Owners(owners) => owners.contains(folder),
        }
    }
}

/// Returns whether a changed path can change the stage's verdict; `home`
/// is the tool's folder.
#[must_use]
pub fn watched(changed: &Changed, home: &str) -> bool {
    let path = changed.path.as_str();
    changed.deleted
        || path == HUB
        || path.ends_with(&format!("/{HUB}"))
        || path == "Cargo.toml"
        || path.ends_with("/Cargo.toml")
        || path == table::PATH
        || claims::LINT_FILES.contains(&path)
        || path.starts_with(&format!("{home}/src/"))
}

/// The folders of the hubs that the change grew: more characters than at
/// the base, or none there. None when the changed set is unknown.
///
/// # Errors
///
/// Returns git's failure when the base cannot be read.
fn grown(
    tree: &Tree,
    context: &Context,
    system: &dyn System,
) -> Result<BTreeSet<String>, ToolFailure> {
    let Change::Known { from, paths, .. } = context.against() else {
        return Ok(BTreeSet::new());
    };
    let changed: Vec<(&str, &str)> = tree
        .hubs
        .keys()
        .filter_map(|folder| {
            let path = hub_path(folder);
            paths
                .iter()
                .find(|changed| changed.path == path)
                .map(|changed| (folder.as_str(), changed.path.as_str()))
        })
        .collect();
    if from == NO_COMMIT {
        return Ok(changed
            .iter()
            .map(|(folder, _)| (*folder).to_owned())
            .collect());
    }
    let wanted: Vec<&str> = changed.iter().map(|(_, path)| *path).collect();
    let before = branch::at_base(system, &context.root, from, &wanted)?;
    Ok(changed
        .iter()
        .filter(|(folder, path)| {
            let now = tree
                .hubs
                .get(*folder)
                .map_or(0, |text| text.chars().count());
            before
                .iter()
                .find(|(old, _)| old == path)
                .is_none_or(|(_, text)| now > text.chars().count())
        })
        .map(|(folder, _)| (*folder).to_owned())
        .collect())
}

/// Every lint id that a file holding a lint names: the tool's sources,
/// `clippy.toml` and the root `Cargo.toml`.
fn defined(tree: &Tree, context: &Context, system: &dyn System) -> BTreeSet<String> {
    let sources = format!("{}/src/", context.home);
    tree.entries
        .iter()
        .filter(|path| path.starts_with(&sources))
        .map(String::as_str)
        .chain(claims::LINT_FILES)
        .filter_map(|path| system.read(&context.root.join(path)).ok())
        .flat_map(|text| claims::ids(&text))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Scope, watched};
    use crate::context::{Change, Changed};

    /// A change judges the hubs above each changed path, and a change that is
    /// unknown, or in a repository with no commit, judges every hub.
    ///
    /// Scenario: a change against `main` of one source file of the crate `kit`;
    /// a change that cannot be read; and the change of a repository that holds
    /// no commit.
    ///
    /// Expected behavior:
    /// - the first change covers the root, `crates`, `crates/cli`,
    ///   `crates/cli/kit` and its `src`;
    /// - it covers neither `crates/wire` nor `tools`;
    /// - the change that cannot be read covers every hub;
    /// - the change with no commit covers every hub.
    #[test]
    fn a_change_judges_the_hubs_above_each_path_and_an_unknown_one_every_hub() {
        let change = Change::Known {
            base: "main".to_owned(),
            from: "0123".to_owned(),
            paths: vec![Changed {
                path: "crates/cli/kit/src/lib.rs".to_owned(),
                deleted: false,
            }],
        };
        let scope = Scope::of(&change);

        for folder in [
            "",
            "crates",
            "crates/cli",
            "crates/cli/kit",
            "crates/cli/kit/src",
        ] {
            assert!(scope.covers(folder), "{folder}");
        }
        assert!(!scope.covers("crates/wire") && !scope.covers("tools"));
        assert_eq!(Scope::of(&Change::Unknown(String::new())), Scope::All);
        let first = Change::Known {
            base: "HEAD".to_owned(),
            from: crate::context::NO_COMMIT.to_owned(),
            paths: Vec::new(),
        };
        assert_eq!(Scope::of(&first), Scope::All);
    }

    /// Whether a path, changed or deleted as the pair says, wakes the stage.
    fn wakes((path, deleted): (&str, bool)) -> bool {
        let changed = Changed {
            path: path.to_owned(),
            deleted,
        };
        watched(&changed, "tools/xtask")
    }

    /// A hub, the map, a manifest, a configuration of a lint, a file of the
    /// stage, or a deleted file wakes the stage `guides`.
    ///
    /// Scenario: seven changed paths: the root hub, a crate's hub, the map, a
    /// crate's manifest, Clippy's configuration, a source file of the stage,
    /// and a deleted page of the specification.
    ///
    /// Expected behavior:
    /// - each wakes the stage.
    #[test]
    fn a_hub_the_map_a_manifest_a_lint_s_file_or_a_deletion_wakes_the_stage() {
        for (path, deleted) in [
            ("AGENTS.md", false),
            ("crates/wire/AGENTS.md", false),
            ("crates/map.toml", false),
            ("crates/cli/kit/Cargo.toml", false),
            ("clippy.toml", false),
            ("tools/xtask/src/stages/guides/class.rs", false),
            ("docs/spec/old.md", true),
        ] {
            assert!(wakes((path, deleted)), "{path}");
        }
    }

    /// Any other changed file leaves the stage `guides` asleep.
    ///
    /// Scenario: six changed paths, none deleted: two source files of the wire,
    /// the specification, a model's source, `Cargo.lock`, and a test of the
    /// tool.
    ///
    /// Expected behavior:
    /// - none wakes the stage.
    #[test]
    fn another_file_leaves_the_stage_asleep() {
        for path in [
            "crates/wire/src/lib.rs",
            "crates/wire/src/reason.rs",
            "docs/spec/kernel.md",
            "models/reference/kernel/admit.py",
            "Cargo.lock",
            "tools/xtask/tests/verify/map.rs",
        ] {
            assert!(!wakes((path, false)), "{path}");
        }
    }
}
