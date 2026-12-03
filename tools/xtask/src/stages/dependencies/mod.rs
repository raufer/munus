// SPDX-License-Identifier: Apache-2.0
//! The stages that hold the workspace's dependencies to its policy: [`deny`],
//! cargo-deny's licences, sources and suppliers (`MAP-006`); [`shear`], a
//! dependency that only tests declare and nothing uses; [`features`], a
//! dependency of tests that turns on a feature of a crate the product ships;
//! [`no_std`], the kernel built for a target with no `std` (`MAP-004`); and
//! [`package`], the published crates as a dependent meets them, a dry run
//! of publishing.
//!
//! The first three place each finding where the change would mend it: on the
//! line of the member's manifest that declares the dependency it is reached
//! through, read as the map lint reads it ([`crate::map::workspace`]).

pub mod deny;
pub mod features;
pub mod no_std;
pub mod package;
pub mod shear;

use std::collections::BTreeMap;

use crate::context::{Change, Context};
use crate::finding::{Outcome, ToolFailure};
use crate::map::workspace::{self, Member, Section};
use crate::stage::tool::{CARGO_INSTALL, Tool, cargo_as_given};
use crate::system::System;

/// The lockfile, from the root.
pub const LOCKFILE: &str = "Cargo.lock";

/// Returns whether `path` is a manifest or the lockfile, which say what the
/// workspace depends on.
#[must_use]
pub fn declares(path: &str) -> bool {
    path == LOCKFILE || path == "Cargo.toml" || path.ends_with("/Cargo.toml")
}

/// Returns whether the change touches a manifest or the lockfile; true when
/// the changed set is unknown.
#[must_use]
pub fn changes_declarations(context: &Context) -> bool {
    match &context.change {
        Change::Unknown(_) => true,
        Change::Known { paths, .. } => paths.iter().any(|changed| declares(&changed.path)),
    }
}

/// Holds the workspace's members as their manifests declare them, and the
/// text of each manifest once it is read.
pub struct Members {
    members: Vec<Member>,
    texts: BTreeMap<String, String>,
}

impl Members {
    /// Reads the members from `cargo metadata --no-deps`, and each manifest.
    ///
    /// # Errors
    ///
    /// Returns cargo's failure when the metadata cannot be read, or this
    /// tool's when a manifest cannot be read.
    pub fn read(context: &Context, system: &dyn System) -> Result<Self, Outcome> {
        let invocation =
            cargo_as_given(context, &["metadata", "--format-version", "1", "--no-deps"]);
        let output = Tool::new("cargo", CARGO_INSTALL).launch(system, &invocation)?;
        let fix = "Run `cargo metadata --format-version 1 --no-deps` alone, and correct the manifest that it names.";
        let failed = |message: String| Outcome::failed(ToolFailure::new("cargo", &message, fix));
        if !output.succeeded() {
            return Err(failed(format!(
                "`cargo metadata` failed: {}",
                output.last_words()
            )));
        }
        let members = workspace::members(&output.stdout, &context.root)
            .map_err(|why| failed(format!("`cargo metadata` printed {why}")))?;
        let mut texts = BTreeMap::new();
        for member in &members {
            let text = system
                .read(&context.root.join(&member.manifest))
                .map_err(|why| {
                    Outcome::failed(ToolFailure::new(
                        "xtask",
                        &format!("The manifest `{}` cannot be read: {why}", member.manifest),
                        &format!(
                            "Make `{}` readable, and run `cargo xtask verify` again.",
                            member.manifest
                        ),
                    ))
                })?;
            texts.insert(member.manifest.clone(), text);
        }
        Ok(Self { members, texts })
    }

    /// Returns the member named `name`.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<&Member> {
        self.members.iter().find(|member| member.name == name)
    }

    /// Returns every member, in cargo's order.
    #[must_use]
    pub fn all(&self) -> &[Member] {
        &self.members
    }

    /// Returns the line of `member`'s manifest that declares its dependency on
    /// the crate `name`, in `section` when it declares it there, else in the
    /// first section that does; 1 when it declares none.
    #[must_use]
    pub fn line(&self, member: &Member, name: &str, section: Section) -> u32 {
        let declared = member
            .dependencies
            .iter()
            .filter(|dependency| dependency.name == name)
            .min_by_key(|dependency| dependency.section != section);
        match (declared, self.texts.get(&member.manifest)) {
            (Some(dependency), Some(text)) => workspace::declared_at(text, dependency),
            (None | Some(_), _) => 1,
        }
    }
}

/// Returns the section that a dependency's kind names, as cargo-deny and
/// cargo print it: `dev`, `build`, or none.
#[must_use]
pub fn section(kind: Option<&str>) -> Section {
    match kind {
        Some("dev") => Section::Tests,
        Some("build") => Section::Build,
        Some(_) | None => Section::Normal,
    }
}

#[cfg(test)]
mod tests {
    use super::{declares, section};
    use crate::map::workspace::Section;

    /// A manifest or the lockfile declares what the workspace depends on, and
    /// no other file does.
    ///
    /// Scenario: six changed paths: the root manifest, `Cargo.lock`, a crate's
    /// manifest, the dependency policy, a crate's source file, and a file whose
    /// name begins with that of a manifest.
    ///
    /// Expected behavior:
    /// - the two manifests and the lockfile declare what the workspace depends
    ///   on;
    /// - the policy, the source file and the other file do not.
    #[test]
    fn a_manifest_or_the_lockfile_declares_what_the_workspace_depends_on() {
        for path in ["Cargo.toml", "Cargo.lock", "crates/wire/Cargo.toml"] {
            assert!(declares(path), "{path}");
        }
        for path in ["deny.toml", "crates/wire/src/lib.rs", "Cargo.toml.orig"] {
            assert!(!declares(path), "{path}");
        }
    }

    /// A kind of dependency, as `cargo metadata` prints it, names its section.
    ///
    /// Scenario: the kinds `dev`, `build` and none.
    ///
    /// Expected behavior:
    /// - `dev` is the section of the tests;
    /// - `build` is the section of the build;
    /// - no kind is the section of the dependencies.
    #[test]
    fn a_kind_names_its_section() {
        assert_eq!(section(Some("dev")), Section::Tests);
        assert_eq!(section(Some("build")), Section::Build);
        assert_eq!(section(None), Section::Normal);
    }
}
