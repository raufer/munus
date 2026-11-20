// SPDX-License-Identifier: Apache-2.0
//! What a change affects in the Rust workspace: which crates, and so which
//! tests.
//!
//! A changed file belongs to the crate whose manifest's folder is the longest
//! that holds it: the crate's `src/`, `tests/`, `examples/` and `benches/`,
//! its manifest, its build script, and any other file under that folder. A
//! change to a file of a crate affects the crate, and so every test of the
//! crate: its unit tests, its integration test binaries and its doc tests.
//! No part of a crate's tests is chosen by the changed file's name: a test
//! under `tests/`, or in a `tests.rs` that a folder's files share, reads
//! source that its name does not say.
//!
//! A file that the workspace's build reads ([`WORKSPACE_FILES`]) affects every
//! crate, as does a changed set that cannot be read. So does this tool's
//! configuration of nextest ([`NEXTEST_CONFIG`]): it lies in a crate's folder,
//! and every crate's tests run under it; and a configuration of the lints or
//! of the format below the root, which the lint stages refuse wherever it
//! lies. A file that a crate's source reads from outside its own folder, such as
//! the map that the tool's tests read, affects that crate as one of its own
//! ([`crate::change::reads`]); when which crate reads what is unknown, a
//! change affects every crate. A file that belongs to no crate, and that
//! neither the build nor a crate's source reads, affects none.

use std::path::Path;

use crate::change::reads::Reads;
use crate::changed::Change;
use crate::context::{Context, Package};

/// The files outside every crate that every crate's build or tests read.
pub const WORKSPACE_FILES: [&str; 11] = [
    "Cargo.toml",
    "Cargo.lock",
    ".cargo/config.toml",
    ".cargo/config",
    "rust-toolchain.toml",
    "rust-toolchain",
    "clippy.toml",
    ".clippy.toml",
    "rustfmt.toml",
    ".rustfmt.toml",
    ".config/nextest.toml",
];

/// The name of nextest's configuration in this tool's folder, which holds the
/// profile that every crate's tests run under.
pub const NEXTEST_CONFIG: &str = "nextest.toml";

/// Holds one affected crate, every test of which the change affects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Affected {
    /// The crate's name.
    pub package: String,
}

/// Names what a change affects in the Rust workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    /// No crate.
    Nothing,
    /// Every crate, and every test.
    Workspace,
    /// These crates, and every test of each: in the order of the changed
    /// set, each crate once.
    Crates(Vec<Affected>),
}

/// Returns what the context's change affects in the Rust workspace.
#[must_use]
pub fn scope(context: &Context) -> Scope {
    let paths = match &context.change {
        Change::Unknown(_) => return Scope::Workspace,
        Change::Known { paths, .. } => paths,
    };
    let reads = match &context.reads {
        Reads::Known(reads) => reads.as_slice(),
        Reads::Unknown(_) => return Scope::Workspace,
    };
    if paths
        .iter()
        .any(|changed| read_by_every_crate(context, &changed.path))
    {
        return Scope::Workspace;
    }
    let mut crates: Vec<Affected> = Vec::new();
    for changed in paths {
        let owned = owner(&context.packages, &changed.path).map(|package| package.name.as_str());
        let readers = reads
            .iter()
            .filter(|read| read.path == changed.path)
            .map(|read| read.package.as_str());
        for name in owned.into_iter().chain(readers) {
            if crates.iter().all(|affected| affected.package != name) {
                crates.push(Affected {
                    package: name.to_owned(),
                });
            }
        }
    }
    if crates.is_empty() {
        Scope::Nothing
    } else {
        Scope::Crates(crates)
    }
}

/// Whether every crate's build or tests read `path`: a file of
/// [`WORKSPACE_FILES`], this tool's configuration of nextest, or a
/// configuration of the lints or of the format below the root, which the
/// lint stages refuse wherever it lies.
fn read_by_every_crate(context: &Context, path: &str) -> bool {
    let file = Path::new(path);
    WORKSPACE_FILES.contains(&path)
        || file == Path::new(&context.home).join(NEXTEST_CONFIG)
        || file
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| LINT_CONFIGURATIONS.contains(&name))
}

/// The names of the lints' and the format's configuration, read in the
/// folder of each crate and every folder above it.
const LINT_CONFIGURATIONS: [&str; 4] = [
    "clippy.toml",
    ".clippy.toml",
    "rustfmt.toml",
    ".rustfmt.toml",
];

/// The crate that `path` belongs to: the one whose manifest's folder is the
/// longest that holds it.
#[must_use]
pub fn owner<'a>(packages: &'a [Package], path: &str) -> Option<&'a Package> {
    packages
        .iter()
        .filter_map(|package| {
            let folder = package.manifest.strip_suffix("Cargo.toml")?;
            path.starts_with(folder).then_some((package, folder.len()))
        })
        .max_by_key(|(_, length)| *length)
        .map(|(package, _)| package)
}

/// Returns cargo's arguments that choose the affected crates: `whole` for the
/// workspace, else `-p` for each crate. A test stage given them runs every
/// test of each crate they choose.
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

#[cfg(test)]
mod tests {
    use super::{Affected, Scope, packages, scope};
    use crate::change::reads::{Read, Reads};
    use crate::changed::{Change, Changed};
    use crate::context::{Context, Package};
    use std::path::PathBuf;

    /// A workspace of the tool, two crates whose folders begin alike,
    /// `crates/graph` and `crates/graphs`, and `inner`, a crate in the folder
    /// of `graph`, with `paths` changed, each with whether the change deletes
    /// it.
    fn context(paths: &[(&str, bool)]) -> Context {
        let package = |name: &str, manifest: &str| Package {
            name: name.to_owned(),
            manifest: manifest.to_owned(),
            published: None,
        };
        Context {
            root: PathBuf::from("/r"),
            target: PathBuf::from("/r/target"),
            cargo: "cargo".to_owned(),
            packages: vec![
                package("xtask", "tools/xtask/Cargo.toml"),
                package("graph", "crates/graph/Cargo.toml"),
                package("inner", "crates/graph/inner/Cargo.toml"),
                package("graphs", "crates/graphs/Cargo.toml"),
            ],
            models: Vec::new(),
            pins: Vec::new(),
            home: "tools/xtask".to_owned(),
            change: Change::Known {
                base: "main".to_owned(),
                from: "abc".to_owned(),
                paths: paths
                    .iter()
                    .map(|(path, deleted)| Changed {
                        path: (*path).to_owned(),
                        deleted: *deleted,
                    })
                    .collect(),
            },
            measured: None,
            reads: Reads::Known(vec![Read {
                path: "crates/map.toml".to_owned(),
                package: "xtask".to_owned(),
            }]),
        }
    }

    fn crates(names: &[&str]) -> Scope {
        Scope::Crates(
            names
                .iter()
                .map(|name| Affected {
                    package: (*name).to_owned(),
                })
                .collect(),
        )
    }

    /// Any file of a crate affects the crate, and so every test of it: the
    /// crate's root, a source file in a folder, the folder's shared tests, a
    /// deleted source file, a file under `tests/`, a recorded case, an
    /// example, a bench, the manifest, a build script and a document. Cargo
    /// is given `-p xtask`, with no narrower choice.
    #[test]
    fn any_file_of_a_crate_affects_the_crate() {
        for (path, deleted) in [
            ("tools/xtask/src/lib.rs", false),
            ("tools/xtask/src/stages/format.rs", false),
            ("tools/xtask/src/stages/tests.rs", false),
            ("tools/xtask/src/old/gone.rs", true),
            ("tools/xtask/tests/verify/selection.rs", false),
            ("tools/xtask/tests/verify/cases/planted.txt", false),
            ("tools/xtask/examples/hubs.rs", false),
            ("tools/xtask/benches/read.rs", false),
            ("tools/xtask/Cargo.toml", false),
            ("tools/xtask/build.rs", false),
            ("tools/xtask/ORIGIN.md", false),
        ] {
            let scope = scope(&context(&[(path, deleted)]));

            assert_eq!(scope, crates(&["xtask"]), "{path}");
            assert_eq!(packages(&scope, "--workspace"), ["-p", "xtask"], "{path}");
        }
    }

    /// A change to some crates affects each once, in the order of the
    /// changed set, and no other: `graph`, whose folder's name begins that of
    /// `graphs`, is not affected by a change to `graphs`.
    #[test]
    fn a_change_to_some_crates_affects_each_once_and_no_other() {
        let scope = scope(&context(&[
            ("README.md", false),
            ("crates/graphs/src/lib.rs", false),
            ("crates/graphs/tests/walk.rs", false),
            ("tools/xtask/src/report/junit.rs", false),
        ]));

        assert_eq!(scope, crates(&["graphs", "xtask"]));
        assert_eq!(
            packages(&scope, "--workspace"),
            ["-p", "graphs", "-p", "xtask"]
        );
    }

    /// A file that two crates' folders hold belongs to the inner crate, and a
    /// path that only opens with a crate's folder belongs to neither; a
    /// nextest configuration in the folder of a crate that is not the tool is
    /// that crate's file.
    #[test]
    fn a_file_belongs_to_the_innermost_crate_whose_folder_holds_it() {
        for (path, owner) in [
            ("crates/graph/inner/src/lib.rs", Some("inner")),
            ("crates/graph/inner/Cargo.toml", Some("inner")),
            ("crates/graph/src/lib.rs", Some("graph")),
            ("crates/graph/innermost.rs", Some("graph")),
            ("crates/graph/nextest.toml", Some("graph")),
            ("crates/graph.md", None),
            ("crates/graphs.md", None),
            ("tools/xtask.md", None),
        ] {
            let expected = owner.map_or(Scope::Nothing, |name| crates(&[name]));

            assert_eq!(scope(&context(&[(path, false)])), expected, "{path}");
        }

        let both = scope(&context(&[
            ("crates/graph/inner/src/lib.rs", false),
            ("crates/graph/src/lib.rs", false),
        ]));

        assert_eq!(both, crates(&["inner", "graph"]));
    }

    /// Each file outside every crate that every crate's build or tests read,
    /// the tool's configuration of nextest, and a configuration of the lints
    /// or the format below the root, affects every crate, whatever else
    /// changed.
    #[test]
    fn a_file_of_the_workspace_s_build_runs_everything() {
        for path in [
            "Cargo.toml",
            "Cargo.lock",
            ".cargo/config.toml",
            ".cargo/config",
            "rust-toolchain.toml",
            "rust-toolchain",
            "clippy.toml",
            ".clippy.toml",
            "rustfmt.toml",
            ".rustfmt.toml",
            ".config/nextest.toml",
            "tools/xtask/nextest.toml",
            "crates/graph/clippy.toml",
            "crates/.rustfmt.toml",
        ] {
            let scope = scope(&context(&[
                (path, false),
                ("crates/graph/src/lib.rs", false),
            ]));

            assert_eq!(scope, Scope::Workspace, "{path}");
            assert_eq!(packages(&scope, "--workspace"), ["--workspace"]);
        }
    }

    /// A file outside every crate that a crate's source reads affects that
    /// crate; when which crate reads what is unknown, every crate.
    #[test]
    fn a_file_that_a_crate_reads_from_outside_its_folder_affects_the_crate() {
        let mut context = context(&[("crates/map.toml", false), ("docs/a.md", false)]);

        assert_eq!(scope(&context), crates(&["xtask"]));

        context.reads = Reads::Unknown("`ast-grep` could not start.".to_owned());

        assert_eq!(scope(&context), Scope::Workspace);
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
