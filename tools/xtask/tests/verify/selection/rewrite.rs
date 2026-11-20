// SPDX-License-Identifier: Apache-2.0
//! `verify` rewrites no file: the stages that run tests start their programs
//! without the variables that tell a test to rewrite what it compares with,
//! pin each empty in cargo's configuration, and `verify` says so when one was
//! set. The fake machine is outside a git repository here, so every stage
//! that the command line asks for runs.

use xtask::finding::Exit;

use crate::fake::{Fake, run};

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
