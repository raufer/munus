// SPDX-License-Identifier: Apache-2.0
//! The form of the rules and their cases, held before perch is asked: a rule
//! that gates, a rule without a case of each label, a case that cannot be
//! read or belongs to no rule, and the root files that stop perch; and the
//! command line, which takes no rule's name beside `--base`.

use xtask::finding::Exit;

use super::{Machine, case, holding, rule, run};

/// The tool line of a run with no key, which every test here meets.
const NO_KEY: &str = "tool `perch` failed: `PERCH_API_KEY` is not set, so perch was not started and nothing was judged; only the workflow `semantic` on GitHub holds the key. — fix: Push the change and read the job `semantic` of its pull request, which judges the change and each rule it touches; here the tool checks the rules' and the cases' form alone.";

/// A rule that gates, or that lacks a case of one label, is a finding at the rule's line.
///
/// Scenario: on a machine with no key, a rule `why` that states `gate: true`
/// with a breach and a hold; a rule `bare` that states no `gate` at all,
/// which perch reads as one that gates, with a breach and a hold; and a rule
/// `lone` that states `gate: false` with a breach alone.
///
/// Expected behavior:
/// - `cargo xtask semantic` exits 1;
/// - it prints one line for each rule, its cases counted and not judged, and
///   then the three `[semantic]` findings, each at the line of its rule's
///   `name`, whole;
/// - its standard error holds the one tool line that says no key is set;
/// - it starts no perch.
#[test]
fn a_rule_that_gates_or_lacks_a_label_of_case_is_a_finding_at_its_line() {
    let machine = holding(&[
        (".perch/rules/why.yaml", rule("why", "true")),
        (".perch/cases/why/bad.toml", case("breach", "bad")),
        (".perch/cases/why/good.toml", case("holds", "good")),
        (".perch/rules/lone.yaml", rule("lone", "false")),
        (".perch/cases/lone/bad.toml", case("breach", "bad")),
        (
            ".perch/rules/bare.yaml",
            rule("bare", "false").replace("  gate: false\n", ""),
        ),
        (".perch/cases/bare/bad.toml", case("breach", "bad")),
        (".perch/cases/bare/good.toml", case("holds", "good")),
    ]);

    let run = run("semantic", &machine);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "bare: 2 cases, 1 breaches and 1 that hold, not judged.",
            "lone: 1 cases, 1 breaches and 0 that hold, not judged.",
            "why: 2 cases, 1 breaches and 1 that hold, not judged.",
            "[semantic] .perch/rules/bare.yaml:1: The rule `bare` gates: perch reads a rule with no `gate: false` as one whose break fails a run, and no rule gates until its owner approves it in `GATING` of `tools/xtask/src/args/semantic.rs`. — fix: Give the rule `bare` the line `gate: false`; it reports each break, and gates once its measured cases are approved and `GATING` names it.",
            "[semantic] .perch/rules/lone.yaml:1: The rule `lone` holds no case that is a hold under `.perch/cases/lone/`, so how often it judges right cannot be measured. — fix: Add a case labelled `holds` under `.perch/cases/lone/`, from the tree or written to the rule's form, with why it bears its label.",
            "[semantic] .perch/rules/why.yaml:1: The rule `why` gates: perch reads a rule with no `gate: false` as one whose break fails a run, and no rule gates until its owner approves it in `GATING` of `tools/xtask/src/args/semantic.rs`. — fix: Give the rule `why` the line `gate: false`; it reports each break, and gates once its measured cases are approved and `GATING` names it.",
        ]
    );
    assert_eq!(run.err, [NO_KEY]);
    assert_eq!(machine.perch(), Vec::<String>::new());
}

/// A root `perch.yaml` or `.env` is a finding of its own, and perch is not started.
///
/// Scenario: a machine with the key, a rule `why` with a breach and a hold,
/// and at the root a `perch.yaml` and a `.env` that names another endpoint.
///
/// Expected behavior:
/// - `cargo xtask semantic` exits 1;
/// - it prints the two `[semantic]` findings, at `.env:1` and
///   `perch.yaml:1`, whole, and no line of a rule;
/// - its standard error is empty;
/// - it starts no perch and no git.
#[test]
fn a_root_perch_yaml_or_env_is_a_finding_and_perch_is_not_started() {
    let machine = holding(&super::tree())
        .with_file("perch.yaml", "scan_types: [defect]\n")
        .with_file(".env", "PERCH_BASE_URL=https://elsewhere.invalid/\n")
        .keyed();

    let run = run("semantic", &machine);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[semantic] .env:1: The root holds `.env`, which perch reads before it asks anything: a `perch.yaml` changes what it asks, and a `.env` is loaded into its environment, where it could send the key to another endpoint; so perch was not started. — fix: Remove `.env`; the tier's rules live in `.perch/rules/`, and perch takes no setting from the tree.",
            "[semantic] perch.yaml:1: The root holds `perch.yaml`, which perch reads before it asks anything: a `perch.yaml` changes what it asks, and a `.env` is loaded into its environment, where it could send the key to another endpoint; so perch was not started. — fix: Remove `perch.yaml`; the tier's rules live in `.perch/rules/`, and perch takes no setting from the tree.",
        ]
    );
    assert_eq!(run.err, Vec::<String>::new());
    assert!(
        machine
            .ran()
            .iter()
            .all(|invocation| invocation.program == "cargo"),
        "{:?}",
        machine.ran()
    );
}

/// A case that cannot be read, or that is a case of no rule, is a finding at the case.
///
/// Scenario: on a machine with no key, the rule `why` with its breach and
/// hold; beside them a case of `why` that states no `why`, one whose unit
/// names a file it does not hold, one whose file lies under `.perch/`, and a
/// case under `.perch/cases/ghost/`, a rule no file holds.
///
/// Expected behavior:
/// - `cargo xtask semantic` exits 1;
/// - after the line of `why`, it prints four `[semantic]` findings, each at
///   line 1 of its case, whole, in the order of their paths;
/// - its standard error holds the one tool line that says no key is set.
#[test]
fn a_case_that_cannot_be_read_or_is_of_no_rule_is_a_finding_at_the_case() {
    let unread = "cannot be read: ";
    let fix = "Write the case as `label` (`breach` or `holds`), `from` (`tree` or `written`), `why`, `unit` and one `[[file]]` for each file it needs, the unit's among them.";
    let machine = Machine::new(&[])
        .with_file(".perch/rules/why.yaml", &rule("why", "false"))
        .with_file(".perch/cases/why/bad.toml", &case("breach", "bad"))
        .with_file(".perch/cases/why/good.toml", &case("holds", "good"))
        .with_file(
            ".perch/cases/why/no-why.toml",
            &case("holds", "x").replace("why = \"Planted.\"\n", ""),
        )
        .with_file(
            ".perch/cases/why/no-file.toml",
            &case("holds", "x").replace("unit = \"tools/a.rs::x\"", "unit = \"tools/b.rs::x\""),
        )
        .with_file(
            ".perch/cases/why/hidden.toml",
            &case("holds", "x")
                .replace("path = \"tools/a.rs\"", "path = \".perch/a.rs\"")
                .replace("unit = \"tools/a.rs::x\"", "unit = \".perch/a.rs::x\""),
        )
        .with_file(".perch/cases/ghost/bad.toml", &case("breach", "bad"));

    let run = run("semantic", &machine);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "why: 2 cases, 1 breaches and 1 that hold, not judged.".to_owned(),
            "[semantic] .perch/cases/ghost/bad.toml:1: The case is one of the rule `ghost`, which no file of `.perch/rules/` holds. — fix: Move the case to the folder of the rule it is a case of, or remove it with its rule.".to_owned(),
            format!("[semantic] .perch/cases/why/hidden.toml:1: The case {unread}the file `.perch/a.rs` is not a plain path from the root outside `.perch/`. — fix: {fix}"),
            format!("[semantic] .perch/cases/why/no-file.toml:1: The case {unread}its `unit` names `tools/b.rs`, which no `[[file]]` holds. — fix: {fix}"),
            format!("[semantic] .perch/cases/why/no-why.toml:1: The case {unread}it states no `why`. — fix: {fix}"),
        ]
    );
    assert_eq!(run.err, [NO_KEY]);
}

/// A rule's name beside `--base` is refused, and a rule no file holds is a failed tool.
///
/// Scenario: on a machine with the key and the rule `why` with its cases,
/// the command lines `semantic why --base abc`, which names a rule beside a
/// base, and `semantic ghost`, which names a rule that no file holds.
///
/// Expected behavior:
/// - the first exits 2, prints nothing on standard output, and its one
///   tool line says that `--base` takes no rule's name, with the usage as
///   its fix, whole;
/// - the second exits 2, prints nothing on standard output, and its one
///   tool line says that no rule is named `ghost`, whole;
/// - neither starts perch.
#[test]
fn a_rule_named_beside_base_is_refused_and_a_rule_no_file_holds_is_a_failed_tool() {
    let machine = holding(&super::tree()).keyed();

    let beside = run("semantic why --base abc", &machine);
    let ghost = run("semantic ghost", &machine);

    assert_eq!(beside.exit, Exit::ToolFailed);
    assert_eq!(beside.out, Vec::<String>::new());
    assert_eq!(
        beside.err,
        [
            "tool `xtask` failed: `--base` judges the change by every rule, and takes no rule's name. — fix: Run `cargo xtask semantic [RULE …] [--base REF] [--format text|json|github]`."
        ]
    );
    assert_eq!(ghost.exit, Exit::ToolFailed);
    assert_eq!(ghost.out, Vec::<String>::new());
    assert_eq!(
        ghost.err,
        [
            "tool `xtask` failed: No rule of `.perch/rules/` is named `ghost`. — fix: Name a rule as its file names it, or run `cargo xtask semantic` alone for every rule."
        ]
    );
    assert_eq!(machine.perch(), Vec::<String>::new());
}
