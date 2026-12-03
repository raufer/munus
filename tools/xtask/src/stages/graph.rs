// SPDX-License-Identifier: Apache-2.0
//! What the workspace's own description, `cargo metadata --no-deps`, says of
//! each member beyond its name: whether it has a library that
//! `cargo test --doc` tests, and which members it depends on. Read when a
//! change touches some crates, for the stages that need it: the doc tests,
//! which leave out a crate with no library, and the check of the crates that
//! depend on a changed one ([`dependents`]).

use std::path::Path;

use serde_json::Value;

use crate::affected::{Scope, scope};
use crate::context::Context;
use crate::map::workspace::{self, Section};
use crate::stage::tool::cargo_as_given;
use crate::system::System;

/// The kinds of target that `cargo test --doc` tests. A crate with none of
/// them, a binary alone or a `cdylib`, is refused: "no library targets found".
const DOC_TESTED: [&str; 3] = ["lib", "rlib", "proc-macro"];

/// Holds one member as the workspace's own description gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    /// The crate's name.
    pub name: String,
    /// Whether it has a library that `cargo test --doc` tests.
    pub doc_tested: bool,
    /// The members its own code depends on: `[dependencies]` and
    /// `[build-dependencies]`.
    pub code: Vec<String>,
    /// The members its tests alone depend on: `[dev-dependencies]`.
    pub tests: Vec<String>,
}

/// Names what is known of the workspace's members beyond their names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Graph {
    /// Not read: the change's scope is no crate or every crate, and only a
    /// scope of some crates needs it.
    Unread,
    /// The members, in the order of the description.
    Known(Vec<Member>),
    /// It could not be read; the text says why, as a sentence.
    Unknown(String),
}

impl Graph {
    /// Reads the graph from `cargo metadata --no-deps` when the change's
    /// scope is some crates, and else reads nothing.
    #[must_use]
    pub fn read(context: &Context, system: &dyn System) -> Self {
        if !matches!(scope(context), Scope::Crates(_)) {
            return Self::Unread;
        }
        let invocation =
            cargo_as_given(context, &["metadata", "--format-version", "1", "--no-deps"]);
        match system.run(&invocation) {
            Ok(output) if output.succeeded() => Self::from_metadata(&output.stdout, &context.root)
                .unwrap_or_else(|why| Self::Unknown(format!("`cargo metadata` printed {why}."))),
            Ok(output) => {
                Self::Unknown(format!("`cargo metadata` failed: {}", output.last_words()))
            }
            Err(_) => Self::Unknown("`cargo metadata` could not start.".to_owned()),
        }
    }

    /// Reads the graph from what `cargo metadata --no-deps` printed: each
    /// member's targets, and its dependencies by path on other members.
    ///
    /// # Errors
    ///
    /// Returns what is missing when the text is not cargo's description of a
    /// workspace.
    pub fn from_metadata(text: &str, root: &Path) -> Result<Self, String> {
        let declared = workspace::members(text, root)?;
        let metadata: Value =
            serde_json::from_str(text).map_err(|error| format!("no JSON: {error}"))?;
        let packages = metadata
            .get("packages")
            .and_then(Value::as_array)
            .ok_or("no `packages`")?;
        let named = |folder: Option<&String>| {
            declared
                .iter()
                .find(|member| folder == Some(&member.folder))
                .map(|member| member.name.clone())
        };
        // `workspace::members` reads the same packages in the same order.
        let members = declared
            .iter()
            .zip(packages)
            .map(|(member, package)| {
                let on = |sections: &[Section]| -> Vec<String> {
                    member
                        .dependencies
                        .iter()
                        .filter(|dependency| sections.contains(&dependency.section))
                        .filter_map(|dependency| named(dependency.folder.as_ref()))
                        .collect()
                };
                Member {
                    name: member.name.clone(),
                    doc_tested: doc_tested(package),
                    code: on(&[Section::Normal, Section::Build]),
                    tests: on(&[Section::Tests]),
                }
            })
            .collect();
        Ok(Self::Known(members))
    }
}

/// Whether a package of the description has a target of a kind that
/// `cargo test --doc` tests.
fn doc_tested(package: &Value) -> bool {
    package
        .get("targets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|target| target.get("kind").and_then(Value::as_array))
        .flatten()
        .any(|kind| kind.as_str().is_some_and(|kind| DOC_TESTED.contains(&kind)))
}

/// Returns the members outside `changed` that a change of `changed` can stop
/// compiling, in the order of `members`: each whose code depends on a crate
/// of `changed`, directly or through others, and each whose tests depend on
/// one of those or of `changed`.
#[must_use]
pub fn dependents(members: &[Member], changed: &[String]) -> Vec<String> {
    let mut reached: Vec<&str> = changed.iter().map(String::as_str).collect();
    loop {
        let more: Vec<&str> = members
            .iter()
            .filter(|member| !reached.contains(&member.name.as_str()))
            .filter(|member| member.code.iter().any(|on| reached.contains(&on.as_str())))
            .map(|member| member.name.as_str())
            .collect();
        if more.is_empty() {
            break;
        }
        reached.extend(more);
    }
    members
        .iter()
        .filter(|member| !changed.contains(&member.name))
        .filter(|member| {
            reached.contains(&member.name.as_str())
                || member.tests.iter().any(|on| reached.contains(&on.as_str()))
        })
        .map(|member| member.name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Graph, Member, dependents};
    use std::path::Path;

    /// Spike 0-18's `kernel`, `store` and `server`, as `cargo metadata
    /// --no-deps` describes them, cut to the fields read; with `audit`, whose
    /// tests alone depend on `store`, `probe`, whose code depends on `audit`,
    /// and one dependency from a registry.
    const STAND_INS: &str = r#"{"packages":[
        {"name":"kernel","manifest_path":"/r/crates/kernel/Cargo.toml","dependencies":[],"targets":[{"kind":["lib"]}]},
        {"name":"store","manifest_path":"/r/crates/store/Cargo.toml","dependencies":[{"name":"kernel","kind":null,"path":"/r/crates/kernel"}],"targets":[{"kind":["lib"]}]},
        {"name":"server","manifest_path":"/r/crates/server/Cargo.toml","dependencies":[{"name":"store","kind":null,"path":"/r/crates/store"},{"name":"memchr","kind":null}],"targets":[{"kind":["bin"]}]},
        {"name":"audit","manifest_path":"/r/crates/audit/Cargo.toml","dependencies":[{"name":"store","kind":"dev","path":"/r/crates/store"}],"targets":[{"kind":["cdylib","rlib"]}]},
        {"name":"probe","manifest_path":"/r/crates/probe/Cargo.toml","dependencies":[{"name":"audit","kind":null,"path":"/r/crates/audit"}],"targets":[{"kind":["proc-macro"]}]}]}"#;

    fn members() -> Vec<Member> {
        match Graph::from_metadata(STAND_INS, Path::new("/r")) {
            Ok(Graph::Known(members)) => members,
            other => panic!("the description is whole: {other:?}"),
        }
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_owned()).collect()
    }

    /// `cargo metadata` gives whether each member has a library, and its
    /// dependencies on other members.
    ///
    /// Scenario: what `cargo metadata --no-deps` prints for five members:
    /// `kernel`, a library with no dependency; `store`, a library on `kernel`;
    /// `server`, a binary on `store` and on a crate from a registry; `audit`, a
    /// C library and a Rust library whose tests alone depend on `store`; and
    /// `probe`, a procedural macro on `audit`.
    ///
    /// Expected behavior:
    /// - `kernel`, `store`, `audit` and `probe` have a library that doc tests
    ///   run on, and `server` has none;
    /// - `store` depends in its code on `kernel`, `server` on `store`, and
    ///   `probe` on `audit`; `audit` depends on `store` in its tests alone; and
    ///   no member depends on the crate from a registry.
    #[test]
    fn the_description_gives_each_member_s_library_and_its_dependencies_on_members() {
        let members = members();

        let read: Vec<(&str, bool, Vec<String>, Vec<String>)> = members
            .iter()
            .map(|m| {
                (
                    m.name.as_str(),
                    m.doc_tested,
                    m.code.clone(),
                    m.tests.clone(),
                )
            })
            .collect();
        assert_eq!(
            read,
            [
                ("kernel", true, names(&[]), names(&[])),
                ("store", true, names(&["kernel"]), names(&[])),
                ("server", false, names(&["store"]), names(&[])),
                ("audit", true, names(&[]), names(&["store"])),
                ("probe", true, names(&["audit"]), names(&[])),
            ]
        );
    }

    /// A crate's dependents are reached through other members, and a dependency
    /// of tests alone ends there.
    ///
    /// Scenario: the same five members, where the tests of `audit` alone depend
    /// on `store`, and `probe` depends on `audit`.
    ///
    /// Expected behavior:
    /// - the dependents of `kernel` are `store`, `server` and `audit`, in that
    ///   order, and not `probe`;
    /// - the dependents of `store` are `server` and `audit`;
    /// - the dependents of `kernel` and `store` together are `server` and
    ///   `audit`, neither named as its own dependent;
    /// - the one dependent of `audit` is `probe`;
    /// - `server` has no dependent.
    #[test]
    fn a_crate_s_dependents_are_reached_through_others_and_a_test_s_dependency_ends_there() {
        let members = members();

        assert_eq!(
            dependents(&members, &names(&["kernel"])),
            ["store", "server", "audit"]
        );
        assert_eq!(
            dependents(&members, &names(&["store"])),
            ["server", "audit"]
        );
        assert_eq!(
            dependents(&members, &names(&["kernel", "store"])),
            ["server", "audit"]
        );
        assert_eq!(dependents(&members, &names(&["audit"])), ["probe"]);
        assert_eq!(
            dependents(&members, &names(&["server"])),
            Vec::<String>::new()
        );
    }

    /// `cargo metadata` that gives a member no `dependencies` is refused.
    ///
    /// Scenario: what `cargo metadata` prints for one member, with no
    /// `dependencies`.
    ///
    /// Expected behavior:
    /// - it is refused with ``no `dependencies` ``.
    #[test]
    fn a_description_without_dependencies_is_refused() {
        let text = r#"{"packages":[{"name":"a","manifest_path":"/r/a/Cargo.toml","targets":[]}]}"#;

        assert_eq!(
            Graph::from_metadata(text, Path::new("/r")),
            Err("no `dependencies`".to_owned())
        );
    }
}
