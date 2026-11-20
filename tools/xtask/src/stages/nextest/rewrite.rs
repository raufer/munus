// SPDX-License-Identifier: Apache-2.0
//! The variables that tell a test to rewrite the files it compares with, and
//! how `verify` keeps them from the tests it runs.
//!
//! A test of snapshots compares what the code gives with a file, and writes
//! the file again when it runs with such a variable set. `verify` rewrites no
//! file, so the stages that run tests start their programs without each
//! variable of [`VARIABLES`], whatever the environment holds, and `verify`
//! says so in a note when one was set. Every other variable, and every other
//! stage's program, passes as it is.
//!
//! Cargo's own configuration can set a variable too, in `[env]`, and cargo
//! and nextest hand it to the tests and to the doc tests. So the program is
//! also given `--config env.<NAME>=""`, which outranks every configuration
//! file: a test reads the variable empty, which asks for no rewrite. A
//! configuration file that sets it as a table, `{ value = …, force = true }`,
//! cannot be merged with that entry, and cargo then refuses to run: a failed
//! tool, never a rewrite.

use crate::map::table::quoted;
use crate::stage::{Kind, Note, Stage};
use crate::system::{Invocation, System};

/// The variables that tell a test of this repository to rewrite what it
/// compares with. A name here is one that a test reads from its environment
/// to write its files again where it would compare with them: `SNAPSHOTS` is
/// the one that the snapshots of `crates/hosts/munus` read. A test that reads
/// another such variable adds its name here.
pub const VARIABLES: [&str; 1] = ["SNAPSHOTS"];

/// Returns `invocation`, a cargo command that runs tests, started without
/// each variable of [`VARIABLES`], and with an entry of cargo's configuration
/// that sets each empty before any `--`.
#[must_use]
pub fn without(invocation: Invocation) -> Invocation {
    VARIABLES.iter().fold(invocation, |mut invocation, name| {
        let at = invocation
            .args
            .iter()
            .position(|arg| arg == "--")
            .unwrap_or(invocation.args.len());
        invocation
            .args
            .splice(at..at, ["--config".to_owned(), format!("env.{name}=\"\"")]);
        invocation.without_env(name)
    })
}

/// Returns the note that `verify` adds when a stage that runs tests ran and
/// the environment sets a variable of [`VARIABLES`]: which variable, that the
/// tests ran without it, and what rewrites the files. `notes` holds what
/// became of each stage of `stages`, in their order.
#[must_use]
pub fn note(stages: &[Box<dyn Stage>], notes: &[Note], system: &dyn System) -> Option<String> {
    let tests_ran = stages
        .iter()
        .zip(notes)
        .any(|(stage, note)| match (stage.kind(), note) {
            (Kind::Test, Note::Ran { .. }) => true,
            (Kind::Test, Note::Skipped { .. })
            | (Kind::Lint, Note::Ran { .. } | Note::Skipped { .. }) => false,
        });
    let set: Vec<&str> = VARIABLES
        .iter()
        .copied()
        .filter(|name| system.var(name).is_some())
        .collect();
    (tests_ran && !set.is_empty()).then(|| {
        format!(
            "the tests ran without {}, set in the environment, so that `verify` rewrites no file. To rewrite the files that a test compares with, run the test's own command.",
            quoted(&set)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::without;
    use crate::system::Invocation;
    use std::path::Path;

    #[test]
    fn a_program_started_through_without_starts_without_snapshots_and_pins_it_empty() {
        let asked = Invocation::new("cargo", &["test", "--doc"], Path::new("/r"))
            .with_env("RUSTDOCFLAGS", "-D warnings");
        let separated = Invocation::new("cargo", &["clippy", "--", "-D"], Path::new("/r"));

        let started = without(asked.clone());

        assert_eq!(started.unset, ["SNAPSHOTS"]);
        assert_eq!(started.env, asked.env);
        assert_eq!(
            started.args,
            ["test", "--doc", "--config", "env.SNAPSHOTS=\"\""]
        );
        assert_eq!(
            without(separated).args,
            ["clippy", "--config", "env.SNAPSHOTS=\"\"", "--", "-D"]
        );
    }
}
