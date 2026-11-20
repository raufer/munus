// SPDX-License-Identifier: Apache-2.0
//! The dependency policy's words and places, each from a real run on a
//! scratch repository of the tree with one fault planted: a tree with no
//! policy, or with one under another name that cargo-deny would search for,
//! a policy that does not parse, a crate of the workspace under a licence the
//! policy does not allow, a third-party crate that depends on a supplier, a
//! licence that only a test's dependency would place, and an error of
//! cargo-deny's with no code.
//! Each case under `cases/deny/` that is not a whole recorded run holds, after
//! a comment that says what it is, what `cargo metadata` printed, what
//! cargo-deny printed on standard error with its exit, the stage's own lines
//! of what `verify --fast` printed, each member's manifest, and the policy it
//! ran under.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, heads, run};

/// The command line whose answer a case records.
const DENY: &str =
    "cargo deny --offline --format json --config deny.toml check licenses bans sources";

/// Returns the fake machine of a case, inside git with the policy changed,
/// and the lines of the stage that the real run printed.
fn planted(case: &str) -> (Fake, Vec<String>) {
    let mut fake = Fake::clean().in_git("M\0deny.toml\0", "");
    let mut printed = Vec::new();
    for section in case.split("=== ").skip(1) {
        let (title, body) = section.split_once('\n').unwrap_or((section, ""));
        if title == "cargo metadata --format-version 1 --no-deps" {
            fake = fake.answering("cargo metadata", exits(0, body));
        } else if title == "verify --fast" {
            printed = body.lines().map(str::to_owned).collect();
        } else if let Some(code) = title
            .strip_prefix(DENY)
            .and_then(|rest| rest.strip_prefix(": exit "))
        {
            let code = code.parse().unwrap_or(1);
            fake = fake.answering(DENY, Answer::Exits(code, String::new(), body.to_owned()));
        } else {
            fake = fake.with_file(&format!("/r/{title}"), body);
        }
    }
    (fake, printed)
}

/// Runs `verify --fast` on a case and holds that it printed what the real run
/// printed; returns the start of each line.
fn replayed(case: &str) -> Vec<String> {
    let (fake, printed) = planted(case);

    let run = run("verify --fast", &fake);

    assert_eq!(run.out, printed);
    assert_eq!(run.exit, Exit::Findings);
    heads(&run.out)
}

/// A tree with no policy is one finding, which names the file.
///
/// Scenario: on a scratch repository of the tree, `deny.toml` is removed, and
/// cargo-deny says that its configuration's path does not exist, recorded from
/// a real run; it is replayed in git with the policy changed.
///
/// Expected behavior:
/// - `verify --fast` prints the stage's lines that the real run printed, and
///   exits 1, with one `[deny]` finding at `deny.toml:1`;
/// - the case holds no `deny.toml`;
/// - the case holds cargo-deny's error that `/r/deny.toml` does not exist.
#[test]
fn a_tree_with_no_policy_is_one_finding_that_names_the_file() {
    let case = include_str!("../cases/deny/deny-no-policy.txt");

    assert_eq!(replayed(case), ["[deny] deny.toml:1"]);
    assert!(!case.contains("=== deny.toml\n"));
    assert!(case.contains("config path '/r/deny.toml' doesn't exist"));
}

/// A policy under another name is never read, and the missing one is the finding.
///
/// Scenario: two scratch repositories of the tree whose policy is moved to
/// `.deny.toml`, a name that cargo-deny searches for when it is given none,
/// each recorded from a real run: in one the policy is as it was, in the other
/// it also allows `GPL-3.0-only`. What varies is the policy under the other
/// name.
///
/// Expected behavior:
/// - for each, `verify --fast` prints what the real run printed, and exits 1,
///   with one `[deny]` finding at `deny.toml:1`;
/// - each case holds `.deny.toml` and no `deny.toml`;
/// - the looser case's policy allows `GPL-3.0-only`.
#[test]
fn a_policy_under_another_name_is_never_read_and_the_missing_one_is_the_finding() {
    for case in [
        include_str!("../cases/deny/deny-hidden.txt"),
        include_str!("../cases/deny/deny-hidden-looser.txt"),
    ] {
        assert_eq!(replayed(case), ["[deny] deny.toml:1"]);
        assert!(case.contains("=== .deny.toml\n") && !case.contains("=== deny.toml\n"));
    }
    assert!(include_str!("../cases/deny/deny-hidden-looser.txt").contains("\"GPL-3.0-only\","));
}

/// A policy that does not parse is a finding at its line, and no tool failure.
///
/// Scenario: on a scratch repository of the tree, the policy reads `[sources`
/// for `[sources]`, recorded from a real run with the policy it ran under.
///
/// Expected behavior:
/// - `verify --fast` prints what the real run printed: one `[deny]` finding at
///   `deny.toml:51`;
/// - the finding names no path under `/r/`;
/// - it reports no tool failure;
/// - the case's policy holds `[sources` on a line of its own.
#[test]
fn a_policy_that_does_not_parse_is_a_finding_at_its_line_and_no_failed_tool() {
    let case = include_str!("../cases/deny/deny-unparsed.txt");

    let (fake, printed) = planted(case);
    let run = run("verify --fast", &fake);

    assert_eq!(run.out, printed);
    assert_eq!(heads(&run.out), ["[deny] deny.toml:51"]);
    assert!(!run.out[0].contains("/r/"));
    assert_eq!(crate::fake::tool_lines(&run.err), Vec::<&str>::new());
    assert!(case.contains("\n[sources\n"));
}

/// A crate of the workspace under a licence that the policy does not allow is told to take the workspace's.
///
/// Scenario: on a scratch repository of the tree, `munus` states
/// `GPL-3.0-only` as its own licence, recorded from a real run with the policy
/// it ran under.
///
/// Expected behavior:
/// - `verify --fast` prints what the real run printed, and exits 1, with one
///   `[rejected]` finding at `crates/hosts/munus/Cargo.toml:8`;
/// - its fix says to set `license.workspace = true` in that manifest, so that
///   `munus` carries the workspace's licence.
#[test]
fn a_crate_of_the_workspace_under_a_licence_the_policy_does_not_allow_is_told_to_take_the_workspace_s()
 {
    let case = include_str!("../cases/deny/deny-licence-member.txt");

    assert_eq!(
        replayed(case),
        ["[rejected] crates/hosts/munus/Cargo.toml:8"]
    );
    let (_, printed) = planted(case);
    assert!(printed[0].ends_with(
        "— fix: Set `license.workspace = true` in `crates/hosts/munus/Cargo.toml`, so that `munus` carries the workspace's licence, which `deny.toml` allows."
    ));
}

/// A third-party crate that depends on a supplier is told to enter through the wrapper too.
///
/// Scenario: on a scratch repository of the tree, the policy makes `serde_json`
/// a supplier wrapped by `munus-wire`, and four members and four third-party
/// crates depend on it directly, recorded from a real run with the policy it
/// ran under.
///
/// Expected behavior:
/// - `verify --fast` prints what the real run printed, and exits 1, with eight
///   findings;
/// - four of them, each of a third-party crate, are `MAP-006` at a line of
///   `deny.toml`;
/// - the fix of the one for `jsonschema` says to add it to the wrappers of
///   `serde_json` and give it a line of its own in `[bans] deny`, or to depend
///   on it nowhere;
/// - the findings that say to remove the dependency name the members `cli`,
///   `munus`, `replay` and `xtask`, in that order.
#[test]
fn a_third_party_crate_that_depends_on_a_supplier_is_told_to_enter_through_the_wrapper_too() {
    let case = include_str!("../cases/deny/deny-supplier-third-party.txt");

    let found = replayed(case);

    assert_eq!(found.len(), 8);
    let (_, printed) = planted(case);
    let third: Vec<&String> = printed
        .iter()
        .filter(|line| line.contains("a third-party crate"))
        .collect();
    assert_eq!(third.len(), 4);
    assert!(
        third
            .iter()
            .all(|line| line.starts_with("[MAP-006] deny.toml:"))
    );
    assert!(third.iter().any(|line| line.ends_with(
        "— fix: Add `jsonschema` to the `wrappers` of `serde_json` in `deny.toml`, and give `jsonschema` a line of its own in `[bans] deny` with those same wrappers, so that it too is reached through them alone; or depend on `jsonschema` nowhere."
    )));
    let members: Vec<&str> = printed
        .iter()
        .filter(|line| line.contains("— fix: Remove this dependency"))
        .filter_map(|line| line.split('`').nth(1))
        .collect();
    assert_eq!(members, ["cli", "munus", "replay", "xtask"]);
}

/// A licence is placed on the line that brings the crate, and never on a test's.
///
/// Scenario: on a scratch repository of the tree, the policy no longer allows
/// `Zlib`, the licence of `foldhash`, which a dependency of `cli` brings into
/// its build and which `cli` also declares for its tests, recorded from a real
/// run with the policy it ran under.
///
/// Expected behavior:
/// - `verify --fast` prints what the real run printed, and exits 1, with one
///   `[rejected]` finding at `crates/cli/cli/Cargo.toml:19`;
/// - the 19th line of the case's manifest of `cli` is the line of
///   `serde_json`;
/// - that manifest also declares `foldhash = "0.2.0"`.
#[test]
fn a_licence_is_placed_on_the_line_that_brings_the_crate_and_never_on_a_test_s() {
    let case = include_str!("../cases/deny/deny-licence-tests.txt");

    assert_eq!(replayed(case), ["[rejected] crates/cli/cli/Cargo.toml:19"]);
    let manifest = case
        .split("=== crates/cli/cli/Cargo.toml\n")
        .nth(1)
        .unwrap_or_default();
    let lines: Vec<&str> = manifest.lines().collect();
    assert!(lines[18].starts_with("serde_json = "));
    assert!(lines.contains(&"foldhash = \"0.2.0\""));
}

/// An error of cargo-deny with no code carries the stage's id.
///
/// Scenario: on a scratch repository of the tree, the policy allows the git
/// source `not a url`, and cargo-deny's error carries no code, recorded from a
/// real run with the policy it ran under.
///
/// Expected behavior:
/// - `verify --fast` prints what the real run printed, and exits 1, with one
///   `[deny]` finding at `deny.toml:56`;
/// - the case's error of cargo-deny, that it failed to parse a URL, is an
///   object of fields with no code;
/// - the case's policy holds `allow-git = ["not a url"]`.
#[test]
fn an_error_of_cargo_deny_with_no_code_carries_the_stage_s_id() {
    let case = include_str!("../cases/deny/deny-uncoded.txt");

    assert_eq!(replayed(case), ["[deny] deny.toml:56"]);
    let error = case
        .lines()
        .find(|line| line.contains(r#""message":"failed to parse url""#))
        .unwrap_or_default();
    assert!(error.starts_with(r#"{"fields":{"#) && !error.contains(r#""code""#));
    assert!(case.contains("allow-git = [\"not a url\"]"));
}

/// Every case of the policy holds the policy it ran under.
///
/// Scenario: the nine recorded cases of the dependency policy that ran under a
/// policy: a licence, a source, a supplier and its control, a member's licence,
/// a third-party crate, a test's licence, an error with no code, and a policy
/// that does not parse. What varies is the case.
///
/// Expected behavior:
/// - each case holds a policy with a `[licenses]` table;
/// - the policy of the case of a supplier names `munus-cli` its wrapper;
/// - the policy of the case of the third-party crates names `munus-wire` its
///   wrapper.
#[test]
fn every_case_of_the_policy_holds_the_policy_it_ran_under() {
    for (name, case) in [
        (
            "deny-licence",
            include_str!("../cases/deny/deny-licence.txt"),
        ),
        ("deny-source", include_str!("../cases/deny/deny-source.txt")),
        (
            "deny-supplier",
            include_str!("../cases/deny/deny-supplier.txt"),
        ),
        (
            "deny-supplier-control",
            include_str!("../cases/deny/deny-supplier-control.txt"),
        ),
        (
            "deny-licence-member",
            include_str!("../cases/deny/deny-licence-member.txt"),
        ),
        (
            "deny-supplier-third-party",
            include_str!("../cases/deny/deny-supplier-third-party.txt"),
        ),
        (
            "deny-licence-tests",
            include_str!("../cases/deny/deny-licence-tests.txt"),
        ),
        (
            "deny-uncoded",
            include_str!("../cases/deny/deny-uncoded.txt"),
        ),
        (
            "deny-unparsed",
            include_str!("../cases/deny/deny-unparsed.txt"),
        ),
    ] {
        let policy = case
            .split("=== /r/deny.toml\n")
            .nth(1)
            .or_else(|| case.split("=== deny.toml\n").nth(1));
        assert!(
            policy.is_some_and(|policy| policy.contains("[licenses]")),
            "{name}"
        );
    }
    assert!(include_str!("../cases/deny/deny-supplier.txt").contains("wrappers = [\"munus-cli\"]"));
    assert!(
        include_str!("../cases/deny/deny-supplier-third-party.txt")
            .contains("wrappers = [\"munus-wire\"]")
    );
}

/// A policy that allows no licence is one finding at the policy.
///
/// Scenario: on a scratch repository of the tree, `deny.toml` is emptied,
/// and cargo-deny refuses each of 51 crates, recorded from a real run.
///
/// Expected behavior:
/// - the run exits 1;
/// - the run prints what the real run printed: one `[deny]` finding at
///   `deny.toml:1`, saying the policy allows no licence;
/// - the case holds the policy it ran under, an empty file, and cargo-deny's
///   51 refusals.
#[test]
fn a_policy_that_allows_no_licence_is_one_finding_at_the_policy() {
    let case = include_str!("../cases/deny/deny-emptied.txt");

    assert_eq!(replayed(case), ["[deny] deny.toml:1"]);
    let (_, printed) = planted(case);
    assert!(printed[0].contains("`deny.toml` allows no licence"));
    assert!(case.ends_with("=== deny.toml\n"));
    assert_eq!(case.matches("\"code\":\"rejected\"").count(), 51);
}
