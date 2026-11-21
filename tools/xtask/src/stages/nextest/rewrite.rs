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
//! Cargo's own configuration can set a variable too: an entry under `[env]`,
//! forced or not, reaches every test that cargo and nextest start, the doc
//! tests among them, whatever the environment holds. So the tree's
//! configuration sets none of them: an entry for a variable of the list, in
//! a file of [`CONFIGURATIONS`] or in a file that one of them includes, is
//! the finding `[rewrite]` at the entry's line, and the stages that run tests
//! start no program ([`entries`]). The configuration that cargo reads outside
//! the tree, in the folders above it and in cargo's home, is not read here;
//! against it the program is also given `--config env.<NAME>=""`, which
//! outranks a plain entry there, so that a test reads the variable empty and
//! rewrites nothing. A forced entry cannot be merged with it, and cargo then
//! refuses to run: a failed tool, never a rewrite. Not held: a `runner` of
//! the tree's cargo configuration can still set such a variable, and so can
//! a test's own code.

use toml::de::{DeTable, DeValue};

use crate::change::reads::joined;
use crate::context::Context;
use crate::finding::Finding;
use crate::finding::lints::Staged;
use crate::map::table::{line_of, quoted};
use crate::stage::{Kind, Note, Stage};
use crate::system::{Invocation, System};

/// The variables that tell a test of this repository to rewrite what it
/// compares with. A name here is one that a test reads from its environment
/// to write its files again where it would compare with them: `SNAPSHOTS` is
/// the one that the snapshots of `crates/hosts/munus` read. A test that reads
/// another such variable adds its name here.
pub const VARIABLES: [&str; 1] = ["SNAPSHOTS"];

/// The files of the tree that cargo reads its configuration from for a run at
/// the repository's top, from the root: the second is the older name, which
/// cargo still reads, and takes where both are there.
pub const CONFIGURATIONS: [&str; 2] = [".cargo/config.toml", ".cargo/config"];

/// The id of the finding for a variable of [`VARIABLES`] that the tree's
/// cargo configuration sets.
pub const LINT: Staged = Staged::Rewrite;

/// What a stage that runs tests adds to its note when it started none for a
/// `[rewrite]` finding.
pub const HELD: &str = "It started no test: the tree's cargo configuration sets a variable that tells a test to rewrite what it compares with, and `[rewrite]` says where.";

/// Returns one `[rewrite]` finding for each entry, under `[env]` of a file of
/// [`CONFIGURATIONS`] or of a file that one of them includes, that sets a
/// variable of [`VARIABLES`]: at the entry's line, whatever its form and its
/// value. A stage that runs tests starts no program while there is one.
#[must_use]
pub fn entries(context: &Context, system: &dyn System) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut files: Vec<String> = CONFIGURATIONS
        .iter()
        .map(|path| (*path).to_owned())
        .collect();
    // Each file is read once, in the order it was named, so that a file that
    // includes itself ends the walk.
    let mut next = 0;
    while let Some(path) = files.get(next).cloned() {
        next += 1;
        // No such file sets nothing.
        if let Ok(text) = system.read(&context.root.join(&path)) {
            let (set, included) = read(&path, &text, &VARIABLES);
            found.extend(set);
            for file in included {
                if !files.contains(&file) {
                    files.push(file);
                }
            }
        }
    }
    found
}

/// Returns a finding for each of `variables` that `text`, the configuration
/// at `path`, sets under `[env]`, in the file's order, and the files that it
/// includes, from the root. A text that is not TOML, or whose `env` is no
/// table, sets nothing that cargo reads: cargo refuses it.
fn read(path: &str, text: &str, variables: &[&str]) -> (Vec<Finding>, Vec<String>) {
    let Ok(document) = DeTable::parse(text) else {
        return (Vec::new(), Vec::new());
    };
    let document = document.get_ref();
    let included = document
        .get("include")
        .map_or_else(Vec::new, |include| included(path, include.get_ref()));
    let Some(DeValue::Table(env)) = document.get("env").map(toml::Spanned::get_ref) else {
        return (Vec::new(), included);
    };
    let mut set: Vec<(usize, Finding)> = env
        .keys()
        .filter(|name| variables.contains(&name.get_ref().as_ref()))
        .map(|name| {
            let at = name.span().start;
            let name = name.get_ref();
            let finding = Finding::new(
                LINT,
                path,
                line_of(text, at),
                &format!(
                    "`{path}` sets `{name}` for every program that cargo starts, and a test that finds it writes again the files it compares with, so no test was started."
                ),
                &format!(
                    "Remove the entry. To write the files again, run the test's own command with `{name}` set."
                ),
            );
            (at, finding)
        })
        .collect();
    // In the file's order, whatever order the parser keeps a table's keys in.
    set.sort_by_key(|(at, _)| *at);
    (
        set.into_iter().map(|(_, finding)| finding).collect(),
        included,
    )
}

/// Returns the files that the value of `include`, in the configuration at
/// `path`, names: one path, or a list in which each is a path or a table
/// with a `path`; each from the root, since cargo reads it from the folder of
/// the file that includes it.
fn included(path: &str, include: &DeValue<'_>) -> Vec<String> {
    let named: Vec<&str> = if let DeValue::String(one) = include {
        vec![one.as_ref()]
    } else if let DeValue::Array(list) = include {
        list.iter()
            .filter_map(|item| {
                if let DeValue::String(file) = item.get_ref() {
                    Some(file.as_ref())
                } else if let DeValue::Table(keys) = item.get_ref()
                    && let Some(DeValue::String(file)) =
                        keys.get("path").map(toml::Spanned::get_ref)
                {
                    Some(file.as_ref())
                } else {
                    None
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    named.iter().map(|file| joined(folder, file)).collect()
}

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
/// became of each stage of `stages`, in their order. There is no note where
/// the tree's configuration sets one ([`entries`]): no test ran then, and
/// the finding says why.
#[must_use]
pub fn note(
    stages: &[Box<dyn Stage>],
    notes: &[Note],
    context: &Context,
    system: &dyn System,
) -> Option<String> {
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
    let started = tests_ran && entries(context, system).is_empty();
    (started && !set.is_empty()).then(|| {
        format!(
            "the tests ran without {}, set in the environment, so that `verify` rewrites no file. To rewrite the files that a test compares with, run the test's own command.",
            quoted(&set)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{read, without};
    use crate::system::Invocation;
    use std::path::Path;

    /// The lines at which `text` sets one of `variables`, with each
    /// finding's variable as its message names it.
    fn lines(text: &str, variables: &[&str]) -> Vec<(u32, String)> {
        read(".cargo/config.toml", text, variables)
            .0
            .iter()
            .map(|found| {
                let named = found.message.split('`').nth(3).unwrap_or_default();
                (found.line, named.to_owned())
            })
            .collect()
    }

    /// Every way of writing an entry under cargo's `[env]` is read.
    ///
    /// Scenario: cargo's configuration setting `SNAPSHOTS`, once in each form:
    /// a string under `[env]`; an inline table with `force`, after another
    /// entry; an inline table with its value alone; a table `[env.SNAPSHOTS]`
    /// after another table; a dotted key; an inline table `env` under a
    /// comment; a number; and an empty string.
    ///
    /// Expected behavior:
    /// - each form gives one finding, for `SNAPSHOTS`, at the line that sets
    ///   it.
    #[test]
    fn every_way_of_writing_an_entry_under_env_is_read() {
        for (text, line) in [
            ("[env]\nSNAPSHOTS = \"overwrite\"\n", 2),
            (
                "[env]\nA = \"1\"\n\nSNAPSHOTS = { value = \"overwrite\", force = true }\n",
                4,
            ),
            ("[env]\nSNAPSHOTS = { value = \"overwrite\" }\n", 2),
            (
                "[alias]\nx = \"run\"\n[env.SNAPSHOTS]\nvalue = \"overwrite\"\n",
                3,
            ),
            ("env.SNAPSHOTS = \"overwrite\"\n", 1),
            ("# first\nenv = { SNAPSHOTS = \"overwrite\" }\n", 2),
            ("[env]\nSNAPSHOTS = 1\n", 2),
            ("[env]\nSNAPSHOTS = \"\"\n", 2),
        ] {
            assert_eq!(
                lines(text, &["SNAPSHOTS"]),
                [(line, "SNAPSHOTS".to_owned())],
                "{text}"
            );
        }
    }

    /// Each listed variable that cargo's configuration sets has its finding,
    /// and no other name does.
    ///
    /// Scenario: a configuration that sets `SNAPSHOTS` under `[alias]`, and
    /// under `[env]` sets `SNAPSHOTS_DIR`, `GOLDENS` at line 5, `snapshots` in
    /// lower case, `MY_SNAPSHOTS`, `SNAPSHOTS` at line 8 and `HOME`; the
    /// variables listed are `SNAPSHOTS` and `GOLDENS`.
    ///
    /// Expected behavior:
    /// - the findings are `GOLDENS` at line 5 and `SNAPSHOTS` at line 8, and no
    ///   other.
    #[test]
    fn each_listed_variable_that_is_set_has_its_finding_and_no_other_name() {
        let text = "[alias]\nSNAPSHOTS = \"x\"\n[env]\nSNAPSHOTS_DIR = \"a\"\nGOLDENS = \"new\"\nsnapshots = \"b\"\nMY_SNAPSHOTS = \"c\"\nSNAPSHOTS = \"overwrite\"\nHOME = \"/h\"\n";

        assert_eq!(
            lines(text, &["SNAPSHOTS", "GOLDENS"]),
            [(5, "GOLDENS".to_owned()), (8, "SNAPSHOTS".to_owned())]
        );
    }

    /// A configuration names the files it includes, from its own folder.
    ///
    /// Scenario: cargo's configuration in `.cargo/` that includes one file by a
    /// string; one that includes a list of a file, a path through `..` and `.`,
    /// a table with a path, a number, a table with no path, and a list; and one
    /// that includes nothing.
    ///
    /// Expected behavior:
    /// - the one file is `.cargo/more.toml`;
    /// - the list gives `.cargo/a.toml`, `tools/b.toml` and `.cargo/c/d.toml`,
    ///   and nothing for the other entries;
    /// - the configuration that includes nothing names no file.
    #[test]
    fn a_configuration_names_the_files_it_includes_from_its_own_folder() {
        let included = |text: &str| read(".cargo/config.toml", text, &["SNAPSHOTS"]).1;

        assert_eq!(included("include = \"more.toml\"\n"), [".cargo/more.toml"]);
        assert_eq!(
            included(
                "include = [\"a.toml\", \"../tools/./b.toml\", { path = \"c/d.toml\", optional = true }, 3, { optional = true }, [\"e.toml\"]]\n[env]\nSNAPSHOTS = \"overwrite\"\n"
            ),
            [".cargo/a.toml", "tools/b.toml", ".cargo/c/d.toml"]
        );
        assert_eq!(included("[alias]\nxtask = \"run\"\n"), Vec::<String>::new());
    }

    /// A configuration that sets nothing under `[env]` gives no finding.
    ///
    /// Scenario: five texts: a table header left unclosed; a key `env` whose
    /// value is a string; a table `[alias]`; an empty `[env]`; and an empty
    /// text.
    ///
    /// Expected behavior:
    /// - none gives a finding.
    #[test]
    fn a_text_that_sets_nothing_under_env_gives_no_finding() {
        for text in [
            "[env\nSNAPSHOTS = \"overwrite\"\n",
            "env = \"SNAPSHOTS\"\n",
            "[alias]\nxtask = \"run\"\n",
            "[env]\n",
            "",
        ] {
            assert_eq!(lines(text, &["SNAPSHOTS"]), [], "{text}");
        }
    }

    /// A program started through `without` starts without `SNAPSHOTS`, and with
    /// it pinned empty.
    ///
    /// Scenario: an invocation of `cargo test --doc` that sets `RUSTDOCFLAGS`,
    /// and an invocation of `cargo clippy` whose words after `--` go to Clippy.
    ///
    /// Expected behavior:
    /// - the first takes `SNAPSHOTS` from the environment;
    /// - it keeps the variables it sets;
    /// - its words end with `--config` and `env.SNAPSHOTS=""`;
    /// - in the second, `--config` and `env.SNAPSHOTS=""` come before `--`.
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
