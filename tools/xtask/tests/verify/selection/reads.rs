// SPDX-License-Identifier: Apache-2.0
//! A file outside a crate that the crate's source reads affects that crate.
//! `cases/selection/reads-scan.txt` is what ast-grep printed, with the rules
//! that find such reads, over the tree's six crates, cut to the fields
//! `verify` reads. Before, a change to `crates/map.toml` alone ran no test,
//! though the tool's tests read the map; a real run now runs them.

use xtask::finding::Exit;

use crate::fake::{Fake, exits, metadata, run};

/// What ast-grep printed for the tree's crates.
const SCANNED: &str = include_str!("../cases/selection/reads-scan.txt");

/// The tool, the kernel and the command line, as `cargo metadata --no-deps`
/// printed them, cut to their names and manifests.
fn three_crates() -> String {
    metadata("0.13.6").replace(
        "],\"workspace_root\"",
        r#",{"name":"munus-kernel","manifest_path":"/r/crates/contexts/plane/domain/kernel/Cargo.toml","dependencies":[],"targets":[{"name":"munus_kernel","kind":["lib"]}]},{"name":"munus-cli","manifest_path":"/r/crates/cli/cli/Cargo.toml","dependencies":[],"targets":[{"name":"munus_cli","kind":["lib"]}]}],"workspace_root""#,
    )
}

/// The tree with `tracked` changed against `main`, whose crates' sources
/// read what `scanned` says.
fn reading(tracked: &str, scanned: &str) -> Fake {
    Fake::clean()
        .answering("cargo metadata", exits(0, &three_crates()))
        .answering("id: reads-include", exits(0, scanned))
        .in_git(tracked, "")
}

/// The nextest line that runs every test of the crates `chosen` choose.
fn nextest(chosen: &str) -> String {
    format!(
        "cargo nextest run {chosen} --profile verify --config-file /r/tools/xtask/nextest.toml --tool-config-file xtask-store:/r/target/xtask/nextest-store.toml --user-config-file none --cargo-message-format json --config env.SNAPSHOTS=\"\""
    )
}

#[test]
fn a_change_to_the_map_alone_runs_the_tests_of_the_tool_that_reads_it() {
    let fake = reading("M\0crates/map.toml\0", SCANNED);

    let run = run("verify --tests --base main", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines("nextest run"),
        [nextest("-p xtask --no-tests warn")]
    );
    assert!(
        run.err
            .iter()
            .all(|line| !line.starts_with("note: `nextest` did not run")),
        "{:?}",
        run.err
    );
}

#[test]
fn a_change_to_the_specification_runs_the_tests_of_each_crate_that_reads_it_and_no_other() {
    let fake = reading("M\0docs/spec/kernel.md\0", SCANNED);

    run("verify --tests --base main", &fake);

    assert_eq!(
        fake.lines("nextest run"),
        [nextest("-p munus-cli -p munus-kernel --no-tests warn")]
    );
}

#[test]
fn a_file_of_one_crate_that_another_reads_runs_the_tests_of_both() {
    let fake = reading(
        "M\0crates/contexts/plane/domain/kernel/src/lib.rs\0",
        SCANNED,
    );

    run("verify --tests --base main", &fake);

    assert_eq!(
        fake.lines("nextest run"),
        [nextest("-p munus-kernel -p xtask --no-tests warn")]
    );
}

#[test]
fn a_file_that_no_crate_reads_runs_no_test() {
    let fake = reading("M\0docs/AGENTS.md\0", SCANNED);

    run("verify --tests --base main", &fake);

    assert!(!fake.ran("nextest run"));
}

#[test]
fn when_the_sources_cannot_be_read_a_change_affects_every_crate() {
    let fake = Fake::clean()
        .answering("cargo metadata", exits(0, &three_crates()))
        .answering("id: reads-include", exits(2, ""))
        .in_git("M\0docs/AGENTS.md\0", "");

    run("verify --tests --base main", &fake);

    assert_eq!(fake.lines("nextest run"), [nextest("--workspace")]);
}
