// SPDX-License-Identifier: Apache-2.0
//! Code written twice: jscpd in its token mode, at the version pinned in this
//! crate's manifest, compared with the commit the change is measured from. A
//! new exact copy is a finding; a copy that the base already holds is not.
//!
//! jscpd reads every `.rs` file under `crates/` and `tools/` that git does not
//! ignore, and leaves out each `tests/` folder: an integration test and the
//! cases it replays repeat their setup by design. A unit test beside its
//! module cannot be told apart by its path, so it is read. jscpd builds its
//! base itself, from the commit it is given, in a worktree of its own that it
//! removes. A copy that is meant is marked in place, with its reason
//! ([`report::MARKER`]); a marker without one is a finding too.
//!
//! Where there is no base, outside git and in a repository with no commit, it
//! judges nothing, and its note says so.

pub mod report;

use std::path::Path;

use crate::context::{Change, Context, NO_COMMIT};
use crate::finding::{Outcome, ToolFailure};
use crate::stage::tool::Tool;
use crate::stage::{Decision, Kind, Stage};
use crate::system::{Invocation, System};

/// The folders jscpd reads, from the root.
pub const READ: [&str; 2] = ["crates", "tools"];

/// What jscpd leaves out, as its `--ignore` reads a glob.
pub const LEFT_OUT: &str = "**/tests/**";

/// Code written twice.
#[derive(Clone, Copy, Debug)]
pub struct Jscpd;

impl Stage for Jscpd {
    fn name(&self) -> &'static str {
        "jscpd"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        match &context.change {
            Change::Known { paths, .. } if !paths.iter().any(|changed| read(&changed.path)) => {
                Decision::Skip(context.change.untouched(
                    "no `.rs` file under `crates/` or `tools/` outside a `tests/` folder",
                ))
            }
            Change::Unknown(_) | Change::Known { .. } => Decision::Run,
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let Some((base, from, paths)) = context.judged() else {
            return Outcome::default();
        };
        let version = context.pin("jscpd").unwrap_or("its pinned version");
        let tool = Tool::new(
            "jscpd",
            &format!("Install it with `cargo install --locked jscpd --version {version}`."),
        );
        let folder = context.scratch("jscpd");
        let path = folder.join(report::NAME);
        if let Err(why) = system.remove(&path) {
            return Outcome::failed(ToolFailure::new(
                "xtask",
                &format!(
                    "The last report `{}` could not be removed: {why}",
                    path.display()
                ),
                "Make the target directory writable, and run `cargo xtask verify` again.",
            ));
        }
        let output_folder = folder.to_string_lossy();
        let mut args = vec![
            "--format",
            "rust",
            "--reporters",
            "json",
            "--output",
            &output_folder,
            "--absolute",
            "--no-tips",
            "--ignore",
            LEFT_OUT,
            "--baseline-from-ref",
            from,
        ];
        args.extend(READ);
        let invocation = Invocation::new("jscpd", &args, &context.root);
        let output = match tool.launch(system, &invocation) {
            Ok(output) => output,
            Err(failed) => return failed,
        };
        if !output.succeeded() {
            return tool.judge(&invocation, &output, Vec::new());
        }
        let changed: Vec<&str> = paths
            .iter()
            .filter(|changed| !changed.deleted && read(&changed.path))
            .map(|changed| changed.path.as_str())
            .collect();
        let mut outcome = match system.read(&path) {
            Ok(text) => report::new_copies(&text, &context.root, &changed, base),
            Err(why) => Outcome::failed(ToolFailure::new(
                "jscpd",
                &format!(
                    "`jscpd` wrote no report that can be read at `{}`: {why}",
                    path.display()
                ),
                &format!("Run `{}` alone, and read its output.", invocation.shown()),
            )),
        };
        for file in changed {
            if let Ok(text) = system.read(&context.root.join(file)) {
                outcome.findings.extend(report::unreasoned(file, &text));
            }
        }
        outcome
    }

    fn detail(&self, context: &Context) -> Option<String> {
        Some(match context.against() {
            Change::Unknown(_) => {
                "The changed set is unknown, so no copy was judged against a base.".to_owned()
            }
            Change::Known { from, .. } if from == NO_COMMIT => {
                "The repository holds no commit, so no copy was judged against a base.".to_owned()
            }
            Change::Known { base, from, .. } => {
                format!("It judged each copy against `{base}`, from `{from}`.")
            }
        })
    }
}

/// Returns whether jscpd reads `path`: a `.rs` file under [`READ`], outside
/// every `tests/` folder.
#[must_use]
pub fn read(path: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|extension| extension == "rs")
        && READ
            .iter()
            .any(|folder| path.starts_with(&format!("{folder}/")))
        && !path.split('/').any(|part| part == "tests")
}

#[cfg(test)]
mod tests {
    use super::read;

    /// A source file is read for copies, and a file of a `tests/` folder, a
    /// recorded case or another file is not.
    ///
    /// Scenario: seven paths: a source of the wire, a source of the tool, an
    /// example of the command line, a test of the command line, a recorded case
    /// of the tool, a manifest, and a model's Python source.
    ///
    /// Expected behavior:
    /// - the two sources and the example are read;
    /// - the test, the case, the manifest and the model's source are not.
    #[test]
    fn a_source_is_read_and_a_test_folder_a_case_or_another_file_is_not() {
        assert!(read("crates/wire/src/lib.rs"));
        assert!(read("tools/xtask/src/stages/mod.rs"));
        assert!(read("crates/cli/cli/examples/words.rs"));
        assert!(!read("crates/cli/cli/tests/cli/main.rs"));
        assert!(!read("tools/xtask/tests/verify/cases/map/map-001.txt"));
        assert!(!read("crates/wire/Cargo.toml"));
        assert!(!read("models/reference/model.py"));
    }
}
