// SPDX-License-Identifier: Apache-2.0
//! The release's part of the tool, over the fake machine of `verify`'s tests:
//! the stage `release`, on the release's own files as the tree holds them,
//! with one fault planted in each case beside the tree's clean run; and
//! `doctor --release`, which checks the tools that only the release runs.

#[expect(
    dead_code,
    reason = "the fake machine serves both test binaries, and this one uses a part of it"
)]
#[path = "../verify/fake.rs"]
mod fake;

use xtask::context::Context;
use xtask::finding::Exit;
use xtask::release::Release;
use xtask::stage::{Decision, Stage};

use fake::{Fake, MANIFEST, exits, manifest, metadata, run};

const WORKFLOW: (&str, &str) = (
    "/r/.github/workflows/release.yml",
    include_str!("../../../../.github/workflows/release.yml"),
);
const PRODUCER: (&str, &str) = (
    "/r/packaging/package.py",
    include_str!("../../../../packaging/package.py"),
);
const LAUNCHER: (&str, &str) = (
    "/r/packaging/npm/munus.js",
    include_str!("../../../../packaging/npm/munus.js"),
);

/// The fake machine with the release's files as the tree holds them.
fn tree() -> Fake {
    Fake::clean()
        .with_file(WORKFLOW.0, WORKFLOW.1)
        .with_file(PRODUCER.0, PRODUCER.1)
        .with_file(LAUNCHER.0, LAUNCHER.1)
}

/// The stage's findings on `fake`, one line each.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, which fails the test that calls it"
)]
fn found(fake: &Fake) -> Vec<String> {
    let context = Context::load(fake).expect("the fake answers cargo metadata");
    let mut outcome = Release.run(&context, fake);
    outcome.settle();
    assert_eq!(outcome.failures, Vec::new());
    outcome.findings.iter().map(ToString::to_string).collect()
}

/// The head of each line: `[id] path:line`.
fn heads(lines: &[String]) -> Vec<&str> {
    lines
        .iter()
        .filter_map(|line| line.split_once(": ").map(|(head, _)| head))
        .collect()
}

#[test]
fn the_release_s_files_as_the_tree_holds_them_are_clean() {
    let fake = tree();

    assert_eq!(found(&fake), Vec::<String>::new());
    assert_eq!(
        fake.lines("package.py"),
        [
            "uv run --no-project packaging/package.py files",
            "uv run --no-project packaging/package.py chooser --out /r/target/xtask/release"
        ]
    );
}

#[test]
fn a_line_of_the_workflow_that_spells_the_version_is_a_finding_at_that_line() {
    let workflow = format!(
        "{}      - run: ls out/munus-linux-x64-0.1.0.tgz\n",
        WORKFLOW.1
    );
    let line = workflow.lines().count();
    let fake = tree().with_file(WORKFLOW.0, &workflow);

    let found = found(&fake);

    assert_eq!(
        heads(&found),
        [format!("[release] .github/workflows/release.yml:{line}")]
    );
    assert!(found[0].contains("spells the version `0.1.0`, which `Cargo.toml` states once"));
}

#[test]
fn a_file_of_packaging_that_spells_the_scope_is_a_finding_at_that_line() {
    let producer = PRODUCER
        .1
        .replacen("ROOT = ", "SCOPE = \"@munus\"\nROOT = ", 1);
    let line = producer
        .lines()
        .position(|text| text.starts_with("SCOPE = "))
        .map_or(0, |index| index + 1);
    let fake = tree().with_file(PRODUCER.0, &producer);

    let found = found(&fake);

    assert_eq!(
        heads(&found),
        [format!("[release] packaging/package.py:{line}")]
    );
    assert!(
        found[0].contains("spells the scope `@munus`, which `packaging/release.toml` states once")
    );
}

#[test]
fn a_home_that_states_no_scope_is_a_finding_at_the_home_and_nothing_else_is_judged() {
    let home = fake::RELEASE_HOME.1.replace("npm-scope = \"@munus\"", "");
    let fake = tree().with_file(fake::RELEASE_HOME.0, &home);

    let found = found(&fake);

    assert_eq!(heads(&found), ["[release] packaging/release.toml:1"]);
    assert!(found[0].contains("states no `npm-scope`"));
    assert!(!fake.ran("package.py"));
}

#[test]
fn an_artefact_the_producer_names_at_another_version_is_a_finding() {
    let listing = fake::RELEASE_LISTING.replace(
        "munus-darwin-arm64-0.1.0.tgz",
        "munus-darwin-arm64-0.0.9.tgz",
    );
    let fake = tree().answering("package.py files", exits(0, &listing));

    let found = found(&fake);

    assert_eq!(heads(&found), ["[release] packaging/package.py:1"]);
    assert!(
        found[0].contains(
            "`munus-darwin-arm64-0.0.9.tgz` does not carry the workspace's version `0.1.0`"
        )
    );
}

#[test]
fn a_package_that_chooses_at_another_version_is_a_finding() {
    let chooser = fake::RELEASE_CHOOSER
        .1
        .replace(r#""version":"0.1.0""#, r#""version":"0.2.0""#);
    let fake = tree().with_file(fake::RELEASE_CHOOSER.0, &chooser);

    let found = found(&fake);

    assert_eq!(heads(&found), ["[release] packaging/package.py:1"]);
    assert!(found[0].contains("The npm package that chooses is at `0.2.0`"));
}

/// The fake's workspace with a published crate, `munus-wire`, beside `xtask`.
fn with_a_published_crate() -> String {
    metadata("0.13.6").replace(
        r#"{"packages":["#,
        r#"{"packages":[{"name":"munus-wire","manifest_path":"/r/crates/wire/Cargo.toml","publish":null,"description":"The wire.","license":"Apache-2.0","repository":"https://example.invalid/munus","readme":"README.md","dependencies":[],"targets":[{"name":"munus_wire","kind":["lib"]}]},"#,
    )
}

#[test]
fn a_published_crate_that_states_its_own_version_is_a_finding_at_that_line() {
    let fake = tree()
        .answering("cargo metadata", exits(0, &with_a_published_crate()))
        .with_file(
            "/r/crates/wire/Cargo.toml",
            "[package]\nname = \"munus-wire\"\nversion = \"0.1.0\"\n",
        );

    let found = found(&fake);

    assert_eq!(heads(&found), ["[release] crates/wire/Cargo.toml:3"]);
    assert!(found[0].contains("`munus-wire` states a version of its own"));
    let fake = tree()
        .answering("cargo metadata", exits(0, &with_a_published_crate()))
        .with_file(
            "/r/crates/wire/Cargo.toml",
            "[package]\nname = \"munus-wire\"\nversion.workspace = true\n",
        );
    assert_eq!(self::found(&fake), Vec::<String>::new());
}

#[test]
fn the_stage_runs_for_a_file_of_the_release_or_the_root_manifest_and_for_nothing_else() {
    let decide = |tracked: &str| {
        let fake = tree()
            .answering("cargo metadata", exits(0, &with_a_published_crate()))
            .in_git(tracked, "");
        let mut context = Context::load(&fake).expect("the fake answers cargo metadata");
        context.change = xtask::changed::read(&fake, &context.root, &xtask::changed::Base::Default)
            .expect("the fake answers git");
        Release.decide(&context)
    };

    for path in [
        "M\0packaging/release.toml\0",
        "M\0.github/workflows/release.yml\0",
        "M\0Cargo.toml\0",
        "M\0crates/wire/Cargo.toml\0",
    ] {
        assert_eq!(decide(path), Decision::Run, "{path}");
    }
    assert!(matches!(
        decide("M\0crates/wire/src/lib.rs\0"),
        Decision::Skip(_)
    ));
}

/// The fake machine with `cargo-cyclonedx` pinned at `pin`, as the release's
/// tools are, and reporting `found`.
fn with_cyclonedx(pin: &str, found: &str) -> Fake {
    Fake::clean()
        .answering(
            "cargo metadata",
            exits(
                0,
                &metadata("0.13.6").replace(
                    r#""jscpd":"5.4.3""#,
                    &format!(r#""jscpd":"5.4.3","cargo-cyclonedx":"{pin}""#),
                ),
            ),
        )
        .with_file(
            MANIFEST,
            &format!("{}cargo-cyclonedx = \"{pin}\"\n", manifest("0.13.6")),
        )
        .answering(
            "cyclonedx --version",
            exits(0, &format!("cargo-cyclonedx {found}\n")),
        )
}

#[test]
fn doctor_release_checks_the_release_s_tools_alone() {
    let fake = with_cyclonedx("0.5.10", "0.5.10");

    let checked = run("doctor --release", &fake);

    assert_eq!(checked.exit, Exit::Clean);
    assert!(fake.ran("cargo cyclonedx --version"));
    assert!(!fake.ran("nextest --version") && !fake.ran("rustc --version"));
    let fake = with_cyclonedx("0.5.10", "0.5.10");
    assert_eq!(run("doctor", &fake).exit, Exit::Clean);
    assert!(!fake.ran("cyclonedx --version"));
}

#[test]
fn doctor_release_finds_the_release_s_tool_at_another_version_at_its_pin() {
    let checked = run("doctor --release", &with_cyclonedx("0.5.10", "0.5.9"));

    assert_eq!(checked.exit, Exit::Findings);
    assert_eq!(
        checked.out,
        [
            "[PIN-001] tools/xtask/Cargo.toml:12: `cargo cyclonedx --version` reports 0.5.9, and the pin is 0.5.10. — fix: Install it with `cargo install --locked cargo-cyclonedx --version 0.5.10`. Or set the pin to 0.5.9 in the change that moves the tool to it."
        ]
    );
}

#[test]
fn doctor_release_finds_the_release_s_tool_unpinned_and_fails_when_it_is_missing() {
    let unpinned = run("doctor --release", &Fake::clean());

    assert_eq!(unpinned.exit, Exit::Findings);
    assert_eq!(unpinned.out.len(), 1);
    assert!(unpinned.out[0].contains("The tool `cargo-cyclonedx` has no pin."));
    let missing = run(
        "doctor --release",
        &with_cyclonedx("0.5.10", "0.5.10").answering(
            "cyclonedx --version",
            fake::Answer::Exits(
                101,
                String::new(),
                "error: no such command: `cyclonedx`\n".to_owned(),
            ),
        ),
    );
    assert_eq!(missing.exit, Exit::ToolFailed);
}
