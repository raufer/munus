// SPDX-License-Identifier: Apache-2.0
//! The changed set and what it runs: nothing changed, one model changed, the
//! tool changed, the workspace's build changed, and the two answers outside a
//! git repository.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, run, tool_lines};

/// The notes of the stages that did not run, as `stage: why`.
fn skipped(err: &[String]) -> Vec<String> {
    err.iter()
        .filter_map(|line| line.strip_prefix("note: `"))
        .filter_map(|line| line.split_once("` did not run. "))
        .map(|(stage, why)| format!("{stage}: {why}"))
        .collect()
}

#[test]
fn with_nothing_changed_no_stage_runs_and_each_says_why() {
    let fake = Fake::clean().in_git("", "");

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        run.err.first().map(String::as_str),
        Some("note: the change against `main`, from `0123456789ab`, holds 0 path(s).")
    );
    let why = "Nothing changed against `main`.";
    assert_eq!(
        skipped(&run.err),
        [
            "rustfmt",
            "clippy",
            "rustdoc",
            "wasm32v1-none",
            "reuse",
            "deny",
            "shear",
            "package",
            "site",
            "inheritance",
            "sizes",
            "ast-grep",
            "map",
            "jscpd",
            "guides",
            "known",
            "gen",
            "nextest",
            "doctest",
            "release",
            "models/rebuild-1",
            "models/reference"
        ]
        .map(|stage| format!("{stage}: {why}"))
    );
    assert_eq!(
        run.err.last().map(String::as_str),
        Some("note: `verify` ran 0 of 22 stage(s) in 0.00 s.")
    );
    assert!(
        !fake.ran("cargo clippy")
            && !fake.ran("nextest")
            && !fake.ran("uv run")
            && !fake.ran("reuse lint")
            && !fake.ran("ast-grep")
            && !fake.ran("pnpm")
            && !fake.ran("--example")
    );
}

#[test]
fn a_change_inside_one_model_runs_that_model_s_suite_alone() {
    let fake = Fake::clean().in_git("M\0models/rebuild-1/kernel/admit.py\0", "");

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(fake.lines("uv run").len(), 1);
    assert!(fake.ran("models-rebuild-1.xml") && !fake.ran("models-reference.xml"));
    assert!(fake.ran("reuse lint"));
    assert!(!fake.ran("cargo clippy") && !fake.ran("nextest run") && !fake.ran("cargo test --doc"));
    assert!(skipped(&run.err).contains(
        &"models/reference: The change touches nothing under `models/reference`.".to_owned()
    ));
    assert!(
        skipped(&run.err).contains(
            &"clippy: The change touches no Rust crate and no file of the workspace's build."
                .to_owned()
        )
    );
}

#[test]
fn an_untracked_file_in_a_model_is_part_of_the_change() {
    let fake = Fake::clean().in_git("", "models/reference/tests/test_x.py\0");

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(fake.ran("models-reference.xml") && !fake.ran("models-rebuild-1.xml"));
}

#[test]
fn a_change_to_the_tool_runs_its_stages_on_its_crate_and_the_module_s_tests() {
    let fake = Fake::clean().in_git(
        "M\0tools/xtask/src/stages/format.rs\0D\0tools/xtask/src/old/gone.rs\0",
        "",
    );

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    for stage in [
        "cargo fmt -p xtask",
        "cargo clippy -p xtask",
        "cargo doc -p xtask",
        "cargo test --doc -p xtask",
    ] {
        assert!(fake.ran(stage), "{stage}");
    }
    let nextest = fake.lines("nextest run");
    assert_eq!(nextest.len(), 1);
    assert!(nextest[0].starts_with(
        "cargo nextest run -p xtask -E (package(xtask) & (test(/^old::/) | test(/^stages::format::/))) --no-tests warn"
    ));
    assert!(!fake.ran("uv run"));
}

#[test]
fn a_change_to_the_workspace_s_build_runs_every_crate() {
    let fake = Fake::clean().in_git("M\0Cargo.lock\0", "");

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(fake.ran("cargo nextest run --workspace --profile verify"));
    assert!(fake.ran("cargo test --doc --workspace"));
    assert!(!fake.ran("uv run"));
}

#[test]
fn a_change_to_the_specification_or_a_hub_runs_the_licence_check_and_the_site_alone() {
    let fake = Fake::clean().in_git("M\0docs/spec/kernel.md\0M\0tools/AGENTS.md\0", "");

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(fake.ran("reuse lint") && fake.ran("pnpm run build"));
    assert!(!fake.ran("cargo clippy") && !fake.ran("nextest run") && !fake.ran("uv run"));
}

#[test]
fn outside_a_git_repository_every_stage_runs_and_a_note_says_why() {
    let fake = Fake::clean();

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        run.err.first().map(String::as_str),
        Some(
            "note: `/r` is not in a git repository, so the changed set is unknown. Every stage runs."
        )
    );
    assert_eq!(skipped(&run.err), Vec::<String>::new());
    assert!(
        fake.ran("cargo clippy --workspace")
            && fake.ran("models-rebuild-1.xml")
            && fake.ran("models-reference.xml")
    );
}

#[test]
fn outside_a_git_repository_a_base_is_refused_with_the_fix() {
    let run = run("verify --base main", &Fake::clean());

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `git` failed: `--base main` asks for a comparison with git. `/r` is not in a git repository, so the changed set is unknown. — fix: Run `cargo xtask verify` without `--base` to run every stage, or run it in a git checkout."
        ]
    );
}

#[test]
fn a_base_that_names_no_commit_is_refused() {
    let fake = Fake::clean()
        .in_git("", "")
        .answering("quiet nope", exits(1, ""));

    let run = run("verify --base nope", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert!(
        tool_lines(&run.err)[0].starts_with("tool `git` failed: `--base nope` names no commit.")
    );
}

#[test]
fn without_git_on_the_path_every_stage_runs() {
    let fake = Fake::clean().answering("git rev-parse --show-toplevel", Answer::Missing);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(run.err[0].contains(
        "`git` was not found on `PATH`, so the changed set is unknown. Every stage runs."
    ));
    assert!(
        skipped(&run.err)
            .iter()
            .all(|line| line.ends_with("`--fast` runs the lints alone."))
    );
}
