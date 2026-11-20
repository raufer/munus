// SPDX-License-Identifier: Apache-2.0
//! What a change affects in the Rust workspace: which crates, and in each,
//! which tests.
//!
//! A changed file belongs to the crate whose manifest's folder is the longest
//! that holds it. A changed module runs its own tests, a deleted module its
//! parent's, a changed file under `tests/` that test binary, and any other file
//! of the crate every test of the crate. A file of the workspace's build, such
//! as the root `Cargo.toml` or `Cargo.lock`, affects every crate, as does a
//! changed set that cannot be read.

use crate::changed::{Change, Changed};
use crate::context::{Context, Package};

/// The files outside every crate that every crate's build or tests read.
pub const WORKSPACE_FILES: [&str; 10] = [
    "Cargo.toml",
    "Cargo.lock",
    ".cargo/config.toml",
    "rust-toolchain.toml",
    "rust-toolchain",
    "clippy.toml",
    ".clippy.toml",
    "rustfmt.toml",
    ".rustfmt.toml",
    ".config/nextest.toml",
];

/// Names one part of a crate's tests.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    /// The tests of a module and of the modules under it, such as `stages::format`.
    Module(String),
    /// One integration test binary, such as `verify` for `tests/verify.rs`.
    Binary(String),
}

/// Names which of a crate's tests a change affects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tests {
    /// Every test of the crate.
    All,
    /// These parts alone.
    Parts(Vec<Part>),
}

/// Holds one affected crate and the tests the change affects in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Affected {
    /// The crate's name.
    pub package: String,
    /// Its affected tests.
    pub tests: Tests,
}

/// Names what a change affects in the Rust workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    /// No crate.
    Nothing,
    /// Every crate, and every test.
    Workspace,
    /// These crates, each with its affected tests.
    Crates(Vec<Affected>),
}

/// Returns what the context's change affects in the Rust workspace.
#[must_use]
pub fn scope(context: &Context) -> Scope {
    let paths = match &context.change {
        Change::Unknown(_) => return Scope::Workspace,
        Change::Known { paths, .. } => paths,
    };
    if paths
        .iter()
        .any(|changed| WORKSPACE_FILES.contains(&changed.path.as_str()))
    {
        return Scope::Workspace;
    }
    let mut crates: Vec<Affected> = Vec::new();
    for changed in paths {
        let Some((package, inner)) = owner(&context.packages, &changed.path) else {
            continue;
        };
        let part = part(inner, changed);
        match crates
            .iter_mut()
            .find(|affected| affected.package == package.name)
        {
            Some(affected) => affected.tests = merge(&affected.tests, part),
            None => crates.push(Affected {
                package: package.name.clone(),
                tests: merge(&Tests::Parts(Vec::new()), part),
            }),
        }
    }
    if crates.is_empty() {
        Scope::Nothing
    } else {
        Scope::Crates(crates)
    }
}

/// The crate whose manifest's folder is the longest that holds `path`, and the
/// path from that folder.
fn owner<'a>(packages: &'a [Package], path: &'a str) -> Option<(&'a Package, &'a str)> {
    packages
        .iter()
        .filter_map(|package| {
            let folder = package.manifest.strip_suffix("Cargo.toml")?;
            path.strip_prefix(folder)
                .map(|inner| (package, folder.len(), inner))
        })
        .max_by_key(|(_, length, _)| *length)
        .map(|(package, _, inner)| (package, inner))
}

/// The part of the crate's tests that a changed file of the crate affects;
/// `None` for every test.
fn part(inner: &str, changed: &Changed) -> Option<Part> {
    if let Some(source) = inner.strip_prefix("src/") {
        let found = if changed.deleted {
            parent_module(source)
        } else {
            module(source)
        };
        return found.map(Part::Module);
    }
    let binary = inner.strip_prefix("tests/")?.strip_suffix(".rs")?;
    (!binary.contains('/') && !changed.deleted).then(|| Part::Binary(binary.to_owned()))
}

/// Returns the module of a source file under `src/`; `None` for the crate's
/// root, whose tests are all of them.
#[must_use]
pub fn module(source: &str) -> Option<String> {
    named(&segments(source)?)
}

/// Returns the module above a deleted source file under `src/`, whose own
/// tests are gone with it; `None` for the crate's root.
#[must_use]
pub fn parent_module(source: &str) -> Option<String> {
    let mut segments = segments(source)?;
    segments.pop();
    named(&segments)
}

/// The segments of a source file's module path, `mod.rs` naming its folder.
fn segments(source: &str) -> Option<Vec<&str>> {
    let stem = source.strip_suffix(".rs")?;
    let mut segments: Vec<&str> = stem.split('/').collect();
    if segments.last() == Some(&"mod") {
        segments.pop();
    }
    Some(segments)
}

/// The module that `segments` name; `None` for the crate's root.
fn named(segments: &[&str]) -> Option<String> {
    if segments.first().is_some_and(|first| *first == "bin")
        || segments == ["lib"]
        || segments == ["main"]
    {
        return None;
    }
    (!segments.is_empty()).then(|| segments.join("::"))
}

fn merge(tests: &Tests, part: Option<Part>) -> Tests {
    match (tests, part) {
        (Tests::All, _) | (Tests::Parts(_), None) => Tests::All,
        (Tests::Parts(parts), Some(part)) => {
            let mut parts = parts.clone();
            if !parts.contains(&part) {
                parts.push(part);
                parts.sort();
            }
            Tests::Parts(parts)
        }
    }
}

/// Returns cargo's arguments that choose the affected crates: `whole` for the
/// workspace, else `-p` for each crate.
#[must_use]
pub fn packages(scope: &Scope, whole: &str) -> Vec<String> {
    match scope {
        Scope::Nothing => Vec::new(),
        Scope::Workspace => vec![whole.to_owned()],
        Scope::Crates(crates) => crates
            .iter()
            .flat_map(|affected| ["-p".to_owned(), affected.package.clone()])
            .collect(),
    }
}

/// Returns nextest's filter expression for the affected tests; `None` when
/// every test of the workspace runs.
#[must_use]
pub fn filter(scope: &Scope) -> Option<String> {
    let Scope::Crates(crates) = scope else {
        return None;
    };
    let terms: Vec<String> = crates
        .iter()
        .map(|affected| match &affected.tests {
            Tests::All => format!("package({})", affected.package),
            Tests::Parts(parts) => {
                let chosen: Vec<String> = parts
                    .iter()
                    .map(|part| match part {
                        Part::Module(module) => format!("test(/^{module}::/)"),
                        Part::Binary(binary) => {
                            format!("binary_id({}::{binary})", affected.package)
                        }
                    })
                    .collect();
                format!("(package({}) & ({}))", affected.package, chosen.join(" | "))
            }
        })
        .collect();
    Some(terms.join(" | "))
}

#[cfg(test)]
mod tests {
    use super::{Affected, Part, Scope, Tests, filter, module, packages, parent_module, scope};
    use crate::changed::{Change, Changed};
    use crate::context::{Context, Package};
    use std::path::PathBuf;

    fn context(paths: &[(&str, bool)]) -> Context {
        let mut context = Context {
            root: PathBuf::from("/r"),
            target: PathBuf::from("/r/target"),
            cargo: "cargo".to_owned(),
            packages: vec![Package {
                name: "xtask".to_owned(),
                manifest: "tools/xtask/Cargo.toml".to_owned(),
                published: None,
            }],
            models: Vec::new(),
            pins: Vec::new(),
            home: "tools/xtask".to_owned(),
            change: Change::Unknown(String::new()),
            measured: None,
        };
        context.change = Change::Known {
            base: "main".to_owned(),
            from: "abc".to_owned(),
            paths: paths
                .iter()
                .map(|(path, deleted)| Changed {
                    path: (*path).to_owned(),
                    deleted: *deleted,
                })
                .collect(),
        };
        context
    }

    fn crates(package: &str, tests: Tests) -> Scope {
        Scope::Crates(vec![Affected {
            package: package.to_owned(),
            tests,
        }])
    }

    #[test]
    fn a_source_file_names_its_module_and_a_deleted_one_its_parent() {
        assert_eq!(
            module("stages/format.rs").as_deref(),
            Some("stages::format")
        );
        assert_eq!(module("stages/mod.rs").as_deref(), Some("stages"));
        assert_eq!(parent_module("stages/format.rs").as_deref(), Some("stages"));
        assert_eq!(parent_module("finding.rs"), None);
        assert_eq!(module("lib.rs"), None);
        assert_eq!(module("main.rs"), None);
        assert_eq!(module("notes.txt"), None);
    }

    #[test]
    fn a_changed_module_and_test_binary_run_their_own_tests() {
        let context = context(&[
            ("tools/xtask/src/stages/format.rs", false),
            ("tools/xtask/tests/verify.rs", false),
            ("models/reference/kernel/world.py", false),
        ]);

        let scope = scope(&context);

        assert_eq!(
            scope,
            crates(
                "xtask",
                Tests::Parts(vec![
                    Part::Module("stages::format".to_owned()),
                    Part::Binary("verify".to_owned())
                ])
            )
        );
        assert_eq!(
            filter(&scope).as_deref(),
            Some("(package(xtask) & (test(/^stages::format::/) | binary_id(xtask::verify)))")
        );
        assert_eq!(packages(&scope, "--workspace"), ["-p", "xtask"]);
    }

    #[test]
    fn the_crate_s_root_or_manifest_runs_every_test_of_the_crate() {
        for path in [
            "tools/xtask/src/lib.rs",
            "tools/xtask/Cargo.toml",
            "tools/xtask/nextest.toml",
        ] {
            let scope = scope(&context(&[
                (path, false),
                ("tools/xtask/src/report/junit.rs", false),
            ]));

            assert_eq!(scope, crates("xtask", Tests::All), "{path}");
            assert_eq!(filter(&scope).as_deref(), Some("package(xtask)"));
        }
    }

    #[test]
    fn a_file_of_the_workspace_s_build_runs_everything() {
        for path in ["Cargo.toml", "Cargo.lock", ".cargo/config.toml"] {
            let scope = scope(&context(&[(path, false)]));

            assert_eq!(scope, Scope::Workspace, "{path}");
            assert_eq!(filter(&scope), None);
            assert_eq!(packages(&scope, "--workspace"), ["--workspace"]);
        }
    }

    #[test]
    fn a_change_outside_every_crate_affects_no_crate() {
        let scope = scope(&context(&[
            ("docs/spec/kernel.md", false),
            ("AGENTS.md", false),
            ("models/a/x.py", false),
        ]));

        assert_eq!(scope, Scope::Nothing);
        assert_eq!(packages(&scope, "--workspace"), Vec::<String>::new());
    }

    #[test]
    fn an_unknown_change_affects_the_whole_workspace() {
        let mut context = context(&[]);
        context.change = Change::Unknown("Not a repository.".to_owned());

        assert_eq!(scope(&context), Scope::Workspace);
    }
}
