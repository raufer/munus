// SPDX-License-Identifier: Apache-2.0
//! A lint of cargo's own that stops the build, as cargo's `unused_dependencies`
//! does on a build script's dependency that it does not use: every stage that
//! builds meets it, and the run is that one finding, with no failed tool.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, run, tool_lines};

/// What cargo printed on standard error, in a scratch repository of the tree
/// where `munus-wire` gained a build script and a dependency of it that the
/// script does not use, when that lint stopped the build.
const STOPPED: &str = "   Compiling munus-wire v0.1.0 (/r/crates/wire)
error: unused dependency `memchr`
  --> crates/wire/Cargo.toml:28:1
   |
28 | memchr = \"2.8.3\"
   | ^^^^^^^^^^^^^^^^
   |
   = note: `cargo::unused_dependencies` is set to `deny` in `[lints]`
help: consider removing the dependency on `memchr`
error: could not finalize `munus-wire` (manifest) due to 1 previous error
";

/// What nextest printed after it, when the build it asked of cargo stopped.
const NEXTEST: &str = "error: command `cargo '--color=never' test --no-run '--message-format=json' '--package=munus-wire'` exited with code 101\n";

/// The finding that each stage gives for it.
const FINDING: &str = "[cargo::unused_dependencies] crates/wire/Cargo.toml:28: Unused dependency `memchr`. — fix: Consider removing the dependency on `memchr`.";

/// Each stage that builds, by a key of its command line.
const BUILDS: [&str; 4] = ["cargo clippy", "cargo doc", "cargo test --doc", "--example"];

fn stopped(fake: Fake, key: &str) -> Fake {
    fake.answering(key, Answer::Exits(101, String::new(), STOPPED.to_owned()))
}

/// A lint of cargo's that stops every build is one finding, and no tool failure.
///
/// Scenario: in git, a change to the tool's manifest; every stage that builds,
/// clippy, rustdoc, the doc tests and the generators' examples, meets cargo's
/// `unused_dependencies` stopping the build at a dependency `memchr` of
/// `munus-wire` that nothing uses, as cargo printed it in a scratch repository
/// of the tree; nextest prints the same, with its own error after it.
///
/// Expected behavior:
/// - `verify` prints that one finding, `[cargo::unused_dependencies]` at
///   `crates/wire/Cargo.toml:28`, with cargo's help as its fix;
/// - it reports no tool failure;
/// - it exits 1;
/// - nextest, rustdoc and the doc tests each ran.
#[test]
fn a_cargo_lint_that_stops_every_build_is_one_finding_and_no_failed_tool() {
    let fake = BUILDS.iter().fold(
        Fake::clean().in_git("M\0tools/xtask/Cargo.toml\0", ""),
        |fake, key| stopped(fake, key),
    );
    let fake = fake.answering(
        "nextest run",
        Answer::Exits(101, String::new(), format!("{STOPPED}{NEXTEST}")),
    );

    let run = run("verify", &fake);

    assert_eq!(run.out, [FINDING]);
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
    assert_eq!(run.exit, Exit::Findings);
    assert!(fake.ran("nextest run") && fake.ran("cargo doc") && fake.ran("cargo test --doc"));
}

/// Each stage that builds reads the lint alone, when it is the one stopped.
///
/// Scenario: in git, a change to the tool's manifest, and one stage that builds
/// meets cargo's `unused_dependencies` stopping the build, which is what
/// varies: rustdoc, the doc tests, nextest, or a generator's example.
///
/// Expected behavior:
/// - in each case `verify` prints the one finding,
///   `[cargo::unused_dependencies]` at `crates/wire/Cargo.toml:28`;
/// - in each case it reports no tool failure.
#[test]
fn each_stage_that_builds_reads_the_lint_alone_when_it_is_the_one_stopped() {
    for key in ["cargo doc", "cargo test --doc", "nextest run", "--example"] {
        let fake = stopped(Fake::clean().in_git("M\0tools/xtask/Cargo.toml\0", ""), key);

        let run = run("verify", &fake);

        assert_eq!(run.out, [FINDING], "{key}");
        assert_eq!(tool_lines(&run.err), Vec::<&str>::new(), "{key}");
    }
}

/// What `cargo package` printed on standard error in the same repository,
/// cut to its last lines: the packaged copy of the manifest leaves the build
/// script out, and cargo's lint stops the packaging at a line of that copy.
const PACKAGED: &str = "   Verifying munus-wire v0.1.0 (/r/crates/wire)
error: unused build dependency `memchr`
  --> Cargo.toml:68:21
   |
68 | [build-dependencies.memchr]
   |                     ^^^^^^^
   |
   = note: `cargo::unused_dependencies` is set to `deny` in `[lints]`
help: consider removing the dependency on `memchr`
error: could not parse `munus-wire` (manifest) due to 1 previous error
error: failed to verify package tarball
";

/// A lint of cargo's that stops the packaging is left to the stages that build.
///
/// Scenario: in git, a change to a source file of `wire`; `munus-wire` may be
/// published and states no `readme`, and `cargo package` stops with cargo's
/// `unused_dependencies` on a build dependency, at a line of the packaged copy
/// of the manifest.
///
/// Expected behavior:
/// - `cargo package` ran for `munus-wire`, offline and allowing a dirty tree;
/// - its one finding is `[package]` at `crates/wire/Cargo.toml:1`, which says
///   that the crate states no `readme`;
/// - it reports no tool failure.
#[test]
fn a_cargo_lint_that_stops_the_packaging_is_left_to_the_stages_that_build() {
    let fake = Fake::clean()
        .answering(
            "cargo metadata",
            crate::fake::exits(0, &super::with_a_published_crate()),
        )
        .answering(
            "cargo package -p munus-wire --offline",
            Answer::Exits(101, String::new(), PACKAGED.to_owned()),
        )
        .with_file(
            "/r/crates/wire/Cargo.toml",
            "[package]\nname = \"munus-wire\"\n",
        )
        .in_git("M\0crates/wire/src/lib.rs\0", "");

    let run = run("verify --fast", &fake);

    assert!(fake.ran("cargo package -p munus-wire --offline --allow-dirty"));
    assert_eq!(
        crate::fake::heads(&run.out),
        ["[package] crates/wire/Cargo.toml:1"]
    );
    assert!(run.out[0].contains("states no `readme`"));
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}
