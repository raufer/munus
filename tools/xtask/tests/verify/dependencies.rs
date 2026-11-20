// SPDX-License-Identifier: Apache-2.0
//! The stages that hold the workspace's dependencies: `deny`, a licence, a
//! source and a supplier (`MAP-006`) that the policy does not allow; `shear`,
//! a declared dependency that nothing uses, tests' too; `package`, a published
//! crate whose package does not hold the licence and a tool that may be
//! published; and `features`, a dependency of tests that turns on a feature of
//! a crate the product ships, let in after `shear` as it goes when it is
//! switched on. Each case under `cases/deny/`, `cases/shear/`,
//! `cases/package/` and `cases/features/` was recorded on a
//! scratch git repository, a copy of the tree with one planted fault or its
//! control, run through `cargo xtask verify --fast`; it is read and replayed
//! as the known findings' cases are. `doctor` names each tool whose pin moves.

mod licences;
mod policy;
mod stopped;

use xtask::changed::{self, Base};
use xtask::context::Context;
use xtask::finding::{Exit, ToolFailure};
use xtask::render::Format;
use xtask::stage::{Decision, Scope, Stage};
use xtask::stages::dependencies::deny::Deny;
use xtask::stages::dependencies::features::Features;
use xtask::stages::graph::Graph;

use crate::fake::{Fake, MANIFEST, exits, heads, manifest, metadata};
use crate::known::{NONE, recorded, replayed};

#[test]
fn a_dependency_under_a_licence_the_policy_does_not_allow_is_rejected_at_its_line() {
    assert_eq!(
        replayed(include_str!("cases/deny/deny-licence.txt")),
        ["[rejected] crates/hosts/munus/Cargo.toml:20"]
    );
}

#[test]
fn a_dependency_from_a_git_source_is_refused_at_its_line() {
    assert_eq!(
        replayed(include_str!("cases/deny/deny-source.txt")),
        [
            "[package] crates/hosts/munus/Cargo.toml:1",
            "[source-not-allowed] crates/hosts/munus/Cargo.toml:20"
        ]
    );
}

#[test]
fn a_second_crate_that_depends_on_a_supplier_is_map_006_and_its_wrapper_is_not() {
    assert_eq!(
        replayed(include_str!("cases/deny/deny-supplier.txt")),
        ["[MAP-006] crates/hosts/munus/Cargo.toml:20"]
    );
    assert_eq!(
        replayed(include_str!("cases/deny/deny-supplier-control.txt")),
        NONE
    );
}

#[test]
fn the_policy_runs_for_a_manifest_the_lockfile_or_itself_and_for_nothing_else() {
    let decide = |tracked: &str| {
        let fake = Fake::clean().in_git(tracked, "");
        let mut context = Context::load(&fake).expect("the fake answers cargo metadata");
        context.change =
            changed::read(&fake, &context.root, &Base::Default).expect("the fake answers git");
        Deny.decide(&context)
    };

    for path in [
        "M\0deny.toml\0",
        "M\0Cargo.lock\0",
        "M\0crates/wire/Cargo.toml\0",
    ] {
        assert_eq!(decide(path), Decision::Run, "{path}");
    }
    assert_eq!(
        decide("M\0crates/wire/src/lib.rs\0"),
        Decision::Skip(
            "The change touches no manifest, not `Cargo.lock` and not `deny.toml`.".to_owned()
        )
    );
}

#[test]
fn a_dependency_that_only_tests_declare_and_nothing_uses_is_found() {
    assert_eq!(
        replayed(include_str!("cases/shear/shear-unused.txt")),
        ["[shear/unused_dependency] crates/cli/cli/Cargo.toml:28"]
    );
    assert_eq!(
        replayed(include_str!("cases/shear/shear-control.txt")),
        NONE
    );
}

#[test]
fn a_dependency_of_the_product_that_nothing_uses_is_found_at_its_line() {
    assert_eq!(
        replayed(include_str!("cases/shear/shear-normal.txt")),
        ["[shear/unused_dependency] crates/cli/cli/Cargo.toml:26"]
    );
}

#[test]
fn a_published_crate_whose_package_holds_neither_licence_file_is_refused_for_each() {
    assert_eq!(
        replayed(include_str!("cases/package/package-licence-left-out.txt")),
        [
            "[package] crates/wire/Cargo.toml:1",
            "[package] crates/wire/Cargo.toml:1"
        ]
    );
    let (fake, args, _) = recorded(include_str!("cases/shear/shear-control.txt"));
    let run = crate::fake::run(&args, &fake);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(fake.lines("--list").len(), 4);
}

#[test]
fn a_tool_whose_manifest_drops_publish_false_is_refused_in_the_rule_s_words() {
    let run = replayed(include_str!("cases/package/package-tool-published.txt"));

    assert_eq!(run, ["[package] tools/xtask/Cargo.toml:1"]);
    let (fake, args, _) = recorded(include_str!("cases/package/package-tool-published.txt"));
    let out = crate::fake::run(&args, &fake).out;
    assert!(out[0].contains("a member outside `crates/` states `publish = false`"));
}

/// Runs a recorded case of `features` with the stage let in after `shear`,
/// and checks that it printed what the real run printed; returns the start
/// of each line. A case that answers neither `cargo metadata` nor git is
/// refused as `run` refuses it.
fn with_features(case: &str) -> Result<Vec<String>, ToolFailure> {
    let (fake, _, printed) = recorded(case);
    let mut context = Context::load(&fake)?;
    context.change = changed::read(&fake, &context.root, &Base::Default)?;
    let mut stages = xtask::stages::standard(&context, &Graph::read(&context, &fake));
    let at = stages
        .iter()
        .position(|stage| stage.name() == "shear")
        .map_or(0, |at| at + 1);
    stages.insert(at, Box::new(Features));
    let (mut out, mut err) = (Vec::new(), Vec::new());

    let exit = xtask::verify(
        &stages,
        Scope::Lints,
        Format::Text,
        &context,
        &fake,
        &mut out,
        &mut err,
    );

    let out: Vec<String> = String::from_utf8_lossy(&out)
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(out, printed);
    assert_eq!(exit, Exit::Findings);
    Ok(heads(&out))
}

#[test]
fn a_dependency_of_tests_that_turns_on_a_feature_of_a_shipped_crate_is_found_with_who_asks() {
    let found = with_features(include_str!("cases/features/features-test-only.txt"))
        .expect("the case answers cargo metadata and git");

    assert_eq!(
        found.last().map(String::as_str),
        Some("[features] crates/cli/cli/Cargo.toml:28")
    );
    let line = include_str!("cases/features/features-test-only.txt")
        .lines()
        .find(|line| line.contains("`arbitrary_precision`"))
        .unwrap_or_default();
    assert!(line.contains(
        "`jsonschema-value` turns on the feature `arbitrary_precision` of `serde_json` 1.0.154 in the build of the tests of `munus-cli`"
    ));
}

#[test]
fn the_same_dependency_without_the_feature_adds_no_finding() {
    let control = with_features(include_str!("cases/features/features-control.txt"))
        .expect("the case answers cargo metadata and git");
    let planted = with_features(include_str!("cases/features/features-test-only.txt"))
        .expect("the case answers cargo metadata and git");

    assert_eq!(control.len() + 1, planted.len());
    assert!(control.iter().all(|head| planted.contains(head)));
    assert!(!include_str!("cases/features/features-control.txt").contains("`arbitrary_precision`"));
}

#[test]
fn doctor_names_each_dependency_tool_whose_pin_moves() {
    for (tool, line, reported) in [
        (
            "cargo-deny",
            9,
            "`cargo deny --version` reports 0.21.0, and the pin is 0.20.2.",
        ),
        (
            "cargo-shear",
            10,
            "`cargo shear --version` reports 1.14.0, and the pin is 1.13.5.",
        ),
        (
            "jscpd",
            11,
            "`jscpd --version` reports 5.4.3, and the pin is 5.4.2.",
        ),
    ] {
        let (pinned, moved) = match tool {
            "cargo-deny" => ("0.21.0", "0.20.2"),
            "cargo-shear" => ("1.14.0", "1.13.5"),
            _ => ("5.4.3", "5.4.2"),
        };
        let fake = Fake::clean()
            .answering(
                "cargo metadata",
                exits(
                    0,
                    &metadata("0.13.6").replace(
                        &format!("\"{tool}\":\"{pinned}\""),
                        &format!("\"{tool}\":\"{moved}\""),
                    ),
                ),
            )
            .with_file(
                MANIFEST,
                &manifest("0.13.6").replace(
                    &format!("{tool} = \"{pinned}\""),
                    &format!("{tool} = \"{moved}\""),
                ),
            );

        let run = crate::fake::run("doctor", &fake);

        assert_eq!(run.exit, Exit::Findings, "{tool}");
        assert_eq!(
            run.out,
            [format!(
                "[PIN-001] tools/xtask/Cargo.toml:{line}: {reported} — fix: Install it with `cargo install --locked {tool} --version {moved}`. Or set the pin to {pinned} in the change that moves the tool to it."
            )],
            "{tool}"
        );
    }
}

/// The fake's description of the workspace with one more member, `munus-wire`,
/// which may be published, beside `xtask`, which may not.
fn with_a_published_crate() -> String {
    metadata("0.13.6").replace(
        r#"{"packages":["#,
        r#"{"packages":[{"name":"munus-wire","manifest_path":"/r/crates/wire/Cargo.toml","publish":null,"description":"The wire.","license":"Apache-2.0","repository":"https://example.invalid/munus","readme":null,"dependencies":[],"targets":[{"name":"munus_wire","kind":["lib"]}]},"#,
    )
}

#[test]
fn a_dry_run_of_publishing_packages_each_published_crate_offline_and_holds_what_a_registry_asks() {
    let fake = Fake::clean()
        .answering("cargo metadata", exits(0, &with_a_published_crate()))
        .answering("--list", exits(0, LISTED))
        .in_git("M\0crates/wire/src/lib.rs\0", "");

    let run = crate::fake::run("verify --fast", &fake);

    assert_eq!(
        fake.lines("cargo package"),
        [
            "cargo package -p munus-wire --offline --allow-dirty",
            "cargo package -p munus-wire --list --offline --allow-dirty"
        ]
    );
    assert_eq!(heads(&run.out), ["[package] crates/wire/Cargo.toml:1"]);
    assert!(run.out[0].contains("states no `readme`"));
}

/// What `cargo package --list` prints for a crate whose package holds the
/// licence and the notice.
const LISTED: &str = "Cargo.toml\nCargo.toml.orig\nLICENSE\nNOTICE\nREADME.md\nsrc/lib.rs\n";

#[test]
fn a_published_crate_whose_package_holds_no_notice_is_refused_at_its_manifest() {
    let fake = Fake::clean()
        .answering(
            "cargo metadata",
            exits(
                0,
                &with_a_published_crate().replace(r#""readme":null"#, r#""readme":"README.md""#),
            ),
        )
        .answering("--list", exits(0, &LISTED.replace("NOTICE\n", "")))
        .in_git("M\0crates/wire/src/lib.rs\0", "");

    let run = crate::fake::run("verify --fast", &fake);

    assert_eq!(heads(&run.out), ["[package] crates/wire/Cargo.toml:1"]);
    assert!(run.out[0].contains("holds no `NOTICE`"));
}

#[test]
fn a_tool_that_does_not_state_publish_false_is_refused_and_not_packaged() {
    let fake = Fake::clean()
        .answering(
            "cargo metadata",
            exits(
                0,
                &metadata("0.13.6").replace(
                    r#"{"packages":["#,
                    r#"{"packages":[{"name":"xtask","manifest_path":"/r/tools/xtask/Cargo.toml","publish":null,"dependencies":[],"targets":[{"name":"xtask","kind":["lib"]}]},"#,
                ),
            ),
        )
        .in_git("M\0tools/xtask/Cargo.toml\0", "");

    let run = crate::fake::run("verify --fast", &fake);

    assert_eq!(fake.lines("cargo package"), Vec::<String>::new());
    assert_eq!(heads(&run.out), ["[package] tools/xtask/Cargo.toml:1"]);
    assert!(run.out[0].contains("a member outside `crates/` states `publish = false`"));
}
