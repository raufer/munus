// SPDX-License-Identifier: Apache-2.0
//! `PIN-002`: `verify` asserts `Cargo.lock` before any stage starts and stops
//! at one that does not fit, and every cargo it starts asserts it too, but
//! those whose module says why they go without. The case under
//! `cases/lockfile/` was recorded on a scratch git repository, a copy of the
//! tree with the fault planted, run through `cargo xtask verify --fast`.

use xtask::finding::Exit;

use super::with_a_published_crate;
use crate::fake::{Answer, Fake, exits, heads, run, tool_lines};
use crate::known::recorded;

/// A lockfile that does not fit is one `PIN-002` at the root manifest, and no stage runs.
///
/// Scenario: a recorded change puts a dependency of the tool's manifest back
/// to an older version and leaves `Cargo.lock` as it was; it is judged with
/// `verify --fast`, and cargo, asked with `--locked`, stops where it would
/// write the lockfile.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - its one finding is `PIN-002` at `Cargo.toml:1`, whose fix quotes cargo's
///   `help:` line and names `cargo metadata --format-version 1 --offline`;
/// - the run starts the context's `cargo metadata --no-deps` and the
///   assertion, and nothing else.
#[test]
fn a_lockfile_that_does_not_fit_is_pin_002_at_the_root_manifest_and_no_stage_runs() {
    let (fake, args, printed) = recorded(include_str!("../cases/lockfile/stale.txt"));

    let run = run(&args, &fake);

    assert_eq!(run.out, printed);
    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(heads(&run.out), ["[PIN-002] Cargo.toml:1"]);
    assert!(run.out.iter().all(|line| line.contains(
        "— fix: Cargo says `help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.` Here that command is `cargo metadata --format-version 1 --offline`"
    )));
    assert_eq!(
        fake.lines(""),
        [
            "cargo metadata --format-version 1 --no-deps",
            "cargo metadata --format-version 1 --locked"
        ]
    );
}

/// A workspace that cargo cannot resolve is cargo's failure, and no stage runs.
///
/// Scenario: on the clean machine, the assertion of the lockfile exits 101
/// with an error that is not `--locked`'s: a package that cargo cannot find.
///
/// Expected behavior:
/// - `verify --fast` exits 2 and prints no finding;
/// - its one failed tool is cargo's, with cargo's last words and the command
///   to run alone;
/// - the run starts the context's `cargo metadata --no-deps` and the
///   assertion, and nothing else.
#[test]
fn a_workspace_that_cargo_cannot_resolve_is_cargo_s_failure_and_no_stage_runs() {
    let fake = Fake::clean().answering(
        "cargo metadata --format-version 1 --locked",
        Answer::Exits(
            101,
            String::new(),
            "error: no matching package named `gone` found\n".to_owned(),
        ),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `cargo` failed: `cargo metadata` ended with code 101 and reported no finding. It printed: error: no matching package named `gone` found. — fix: Run `cargo metadata --format-version 1 --locked` alone to read the whole of its output, and correct what stops it."
        ]
    );
    assert_eq!(
        fake.lines(""),
        [
            "cargo metadata --format-version 1 --no-deps",
            "cargo metadata --format-version 1 --locked"
        ]
    );
}

/// Every cargo that `verify` starts asserts the lockfile, but those whose module says why.
///
/// Scenario: `verify --all` over a workspace with a crate that may be
/// published, so that the stages `features` and `package` start cargo too;
/// the packaging fails, so that the lockfile's crates are asked for.
///
/// Expected behavior:
/// - the cargo commands of the run are the whole list, each as it was
///   started: `--locked` in each, but for the context's `cargo metadata
///   --no-deps`, `clippy`, `deny`, `fmt`, and the `cargo run` of the
///   generators and of the replayer.
#[test]
fn every_cargo_that_verify_starts_asserts_the_lockfile_but_those_whose_module_says_why() {
    let fake = Fake::clean()
        .answering("cargo metadata", exits(0, &with_a_published_crate()))
        .answering("cargo package", exits(101, ""));

    run("verify --all", &fake);

    let mut started = fake.lines("cargo ");
    started.sort();
    assert_eq!(
        started,
        [
            "cargo build -p munus-kernel --lib --target wasm32v1-none --message-format json --locked",
            "cargo clippy --workspace --all-targets --message-format json -- -D warnings",
            "cargo deny --offline --format json --config deny.toml check licenses bans sources",
            "cargo doc --workspace --no-deps --message-format json --locked",
            "cargo fetch --locked --offline",
            "cargo fmt --all --check -- --color never --config-path /r/target/xtask/rustfmt.toml",
            "cargo metadata --format-version 1 --locked",
            "cargo metadata --format-version 1 --no-deps",
            "cargo metadata --format-version 1 --no-deps --locked",
            "cargo nextest run --workspace --profile verify --config-file /r/tools/xtask/nextest.toml --tool-config-file xtask-store:/r/target/xtask/nextest-store.toml --user-config-file none --cargo-message-format json --locked --config env.SNAPSHOTS=\"\"",
            "cargo package -p munus-wire --offline --allow-dirty --locked",
            "cargo run --quiet --message-format json -p munus-cli --example words -- --check",
            "cargo run --quiet --message-format json -p munus-wire --example schemas -- --check",
            "cargo run --quiet --message-format json -p replay --example schema -- --check",
            "cargo run --quiet --message-format json -p xtask --example copies -- --check",
            "cargo run --quiet --message-format json -p xtask --example hubs -- --check",
            "cargo run --quiet -p replay -- --passed spec/passed.txt spec/vectors",
            "cargo shear --offline --format json --locked",
            "cargo test --doc --workspace --message-format json --locked --config env.SNAPSHOTS=\"\"",
            "cargo tree -p munus-wire -e normal,build -f {p} {f} --prefix none --locked",
            "cargo tree -p munus-wire -e normal,build,dev -f {p} {f} --prefix none --locked"
        ]
    );
}
