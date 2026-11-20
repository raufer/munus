// SPDX-License-Identifier: Apache-2.0
//! `verify` rewrites no file: the stages that run tests start their programs
//! without the variables that tell a test to rewrite what it compares with,
//! pin each empty in cargo's configuration, and `verify` says so when one was
//! set; where the tree's own cargo configuration sets one, they start no
//! program, and the entry is a finding. The fake machine is outside a git
//! repository here, so every stage that the command line asks for runs.
//!
//! `cases/rewrite/` holds the `.cargo/config.toml` of two real runs in which
//! an edited snapshot was written again through it, before: the tree's own
//! file with an entry under `[env]`, as a string and as a forced table.

use xtask::finding::Exit;

use crate::fake::{Fake, run};

/// The tree's own cargo configuration, which sets no variable.
const OWN: &str = include_str!("../../../../../.cargo/config.toml");
/// The configuration whose `[env]` sets `SNAPSHOTS`, as a string, at line 7.
const PLAIN: &str = include_str!("../cases/rewrite/plain.toml");
/// The same, as a table that forces the value, at line 7.
const FORCED: &str = include_str!("../cases/rewrite/forced.toml");
/// Where the fake machine keeps the tree's cargo configuration.
const CONFIGURATION: &str = "/r/.cargo/config.toml";

/// The finding for an entry of `SNAPSHOTS` at `line` of the file `path`.
fn entry(path: &str, line: u32) -> String {
    format!(
        "[rewrite] {path}:{line}: `{path}` sets `SNAPSHOTS` for every program that cargo starts, and a test that finds it writes again the files it compares with, so no test was started. — fix: Remove the entry. To write the files again, run the test's own command with `SNAPSHOTS` set."
    )
}

/// The note that `verify` adds when `SNAPSHOTS` was set and tests ran.
const NOTE: &str = "note: the tests ran without `SNAPSHOTS`, set in the environment, so that `verify` rewrites no file. To rewrite the files that a test compares with, run the test's own command.";

/// The entry of cargo's configuration that pins the variable empty, which
/// outranks an `[env]` of a configuration file.
const PINNED: &str = "--config env.SNAPSHOTS=\"\"";

/// A machine whose environment tells a snapshot test to rewrite its files.
fn rewriting() -> Fake {
    Fake::clean().with_var("SNAPSHOTS", "overwrite")
}

#[test]
fn the_stages_that_run_tests_start_their_programs_without_the_variable_and_pin_it_empty() {
    let fake = rewriting();

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(fake.found("nextest run", "SNAPSHOTS"), [None]);
    assert_eq!(fake.found("cargo test --doc", "SNAPSHOTS"), [None]);
    for stage in ["nextest run", "cargo test --doc"] {
        let lines = fake.lines(stage);
        assert!(
            lines.len() == 1 && lines.iter().all(|line| line.contains(PINNED)),
            "{lines:?}"
        );
    }
}

#[test]
fn every_other_program_and_every_other_variable_pass_as_they_are() {
    let fake = rewriting().with_var("HOME", "/home");

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    for stage in ["cargo fmt", "cargo clippy", "cargo doc", "reuse lint"] {
        assert_eq!(
            fake.found(stage, "SNAPSHOTS"),
            [Some("overwrite".to_owned())],
            "{stage}"
        );
        assert!(
            fake.lines(stage).iter().all(|line| !line.contains(PINNED)),
            "{stage}"
        );
    }
    for stage in ["nextest run", "cargo test --doc"] {
        assert_eq!(
            fake.found(stage, "HOME"),
            [Some("/home".to_owned())],
            "{stage}"
        );
    }
    assert_eq!(
        fake.found("cargo clippy", "CARGO_BUILD_WARNINGS"),
        [Some("deny".to_owned())]
    );
}

#[test]
fn verify_says_in_its_last_note_that_the_tests_ran_without_a_variable_that_was_set() {
    let fake = rewriting();

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.err.last().map(String::as_str), Some(NOTE));
    assert_eq!(run.err.iter().filter(|line| *line == NOTE).count(), 1);
}

#[test]
fn with_no_such_variable_set_verify_adds_no_note() {
    let fake = Fake::clean().with_var("HOME", "/home");

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(run.err.iter().all(|line| !line.contains("ran without")));
    assert!(
        run.err
            .last()
            .is_some_and(|line| line.starts_with("note: `verify` ran "))
    );
}

#[test]
fn with_the_variable_set_and_no_test_run_verify_adds_no_note() {
    let lints_alone = rewriting();
    let a_document_alone = rewriting().in_git("M\0README.md\0", "");

    for (line, fake) in [
        ("verify --fast", &lints_alone),
        ("verify", &a_document_alone),
    ] {
        let run = run(line, fake);

        assert_eq!(run.exit, Exit::Clean, "{line}");
        assert!(
            !fake.ran("nextest run") && !fake.ran("cargo test"),
            "{line}"
        );
        assert!(
            run.err.iter().all(|line| !line.contains("ran without")),
            "{line}"
        );
    }
}

#[test]
fn an_entry_for_the_variable_in_the_tree_s_cargo_configuration_is_a_finding_and_no_test_starts() {
    for (form, configuration) in [("a string", PLAIN), ("a forced table", FORCED)] {
        for fake in [Fake::clean(), rewriting()] {
            let fake = fake.with_file(CONFIGURATION, configuration);

            let run = run("verify --tests", &fake);

            assert_eq!(run.exit, Exit::Findings, "{form}");
            assert_eq!(run.out, [entry(".cargo/config.toml", 7)], "{form}");
            assert!(
                !fake.ran("nextest run") && !fake.ran("cargo test"),
                "{form}"
            );
            assert!(
                run.err.contains(&"note: `doctest` ran in 0.00 s, with 0 finding(s) and 0 failed tool(s). It started no test: the tree's cargo configuration sets a variable that tells a test to rewrite what it compares with, and `[rewrite]` says where.".to_owned()),
                "{form}: {:?}",
                run.err
            );
            assert!(
                run.err.iter().all(|line| !line.contains("ran without")),
                "{form}"
            );
        }
    }
}

#[test]
fn a_configuration_that_sets_no_listed_variable_gives_no_finding() {
    let others = format!(
        "{OWN}SNAPSHOTS = \"overwrite\"\n\n[env]\nRUST_BACKTRACE = \"1\"\nSNAPSHOTS_DIR = \"overwrite\"\nsnapshots = {{ value = \"overwrite\", force = true }}\n"
    );
    for (which, configuration) in [("the tree's own", OWN), ("other variables", &others)] {
        let fake = Fake::clean().with_file(CONFIGURATION, configuration);

        let run = run("verify --tests", &fake);

        assert_eq!(run.exit, Exit::Clean, "{which}");
        assert_eq!(run.out, Vec::<String>::new(), "{which}");
        assert_eq!(fake.lines("nextest run").len(), 1, "{which}");
        assert_eq!(fake.lines("cargo test --doc").len(), 1, "{which}");
    }
}

#[test]
fn the_older_name_of_the_configuration_is_read_too() {
    let alone = Fake::clean().with_file("/r/.cargo/config", PLAIN);
    let both = Fake::clean()
        .with_file("/r/.cargo/config", PLAIN)
        .with_file(CONFIGURATION, FORCED);

    let older = run("verify --tests", &alone);
    let each = run("verify --tests", &both);

    assert_eq!(older.exit, Exit::Findings);
    assert_eq!(older.out, [entry(".cargo/config", 7)]);
    assert!(!alone.ran("nextest run") && !alone.ran("cargo test"));
    assert_eq!(
        each.out,
        [entry(".cargo/config", 7), entry(".cargo/config.toml", 7)]
    );
}

#[test]
fn an_entry_in_a_file_that_the_configuration_includes_is_a_finding_too() {
    let fake = Fake::clean()
        .with_file(CONFIGURATION, &format!("include = [\"more.toml\"]\n{OWN}"))
        .with_file(
            "/r/.cargo/more.toml",
            "include = \"config.toml\"\n[env]\nSNAPSHOTS = \"overwrite\"\n",
        );

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [entry(".cargo/more.toml", 3)]);
    assert!(!fake.ran("nextest run") && !fake.ran("cargo test"));
}
