// SPDX-License-Identifier: Apache-2.0
//! The forms that let the failure of the secret scan's self-check or of the
//! site's audit through, each still a finding: each is planted around the
//! command in a copy of the workflow, and the held step that runs it is its
//! script changed. A form whose own branch fails is not the stated script
//! either.

use xtask::ci::shape::findings;

/// The repository's workflow, as committed.
const CI: &str = include_str!("../../../../.github/workflows/ci.yml");

const PATH: &str = ".github/workflows/ci.yml";

/// The self-check, as the workflow runs it.
const CANARY: &str = "bash .github/secrets-canary.sh \"$RUNNER_TEMP/canary\" \"${strict[@]}\"";

/// The indent of a script's lines in the workflow.
const INDENT: &str = "          ";

/// The forms that let a command's failure through; `{}` is the command.
const FORMS: [&str; 6] = [
    "{} || true",
    "{} || :",
    "{} || echo it failed",
    "({}; true)",
    "set +e\n          {}",
    "if {}; then echo it passed; fi",
];

/// The line and message of each finding of the workflow with `old` replaced
/// by `new`, once.
fn planted(old: &str, new: &str) -> Vec<(u32, String)> {
    assert_eq!(CI.matches(old).count(), 1, "{old}");
    findings(PATH, &CI.replacen(old, new, 1))
        .into_iter()
        .map(|finding| (finding.line, finding.message))
        .collect()
}

/// The audit's `if`, from its first line to its `fi`.
fn audit_block() -> &'static str {
    let start = CI
        .find("          if ! pnpm --dir site audit; then\n")
        .unwrap_or(0);
    let end = CI
        .get(start..)
        .and_then(|rest| rest.find("          fi\n"))
        .map_or(start, |at| start + at + "          fi\n".len());
    CI.get(start..end).unwrap_or_default()
}

/// What the shape says of the held step `name` of `job` with its script
/// changed, at its line.
fn changed(job: &str, name: &str) -> (u32, String) {
    let line = CI
        .lines()
        .position(|line| line == format!("      - name: {name}"))
        .and_then(|at| u32::try_from(at + 1).ok())
        .unwrap_or(0);
    (
        line,
        format!(
            "The step `{name}` of the job `{job}` runs another script than the one `REQUIRED` states, so a failure of what it judges may not fail the run."
        ),
    )
}

/// Every form that lets the self-check's failure through is found.
///
/// Scenario: the self-check's line is given each form that lets a failure
/// through: `|| true`, `|| :`, `|| echo`, a subshell that ends true,
/// `set +e` before it, and an `if` with no failing branch.
///
/// Expected behavior:
/// - each form is one finding, the scan's step changed, at its line.
#[test]
fn every_form_that_lets_the_self_check_s_failure_through_is_found() {
    let wanted = [changed(
        "verify",
        "Scan the change's commits and messages for secrets",
    )];
    for form in FORMS {
        let found = planted(
            &format!("{INDENT}{CANARY}\n"),
            &format!("{INDENT}{}\n", form.replace("{}", CANARY)),
        );

        assert_eq!(found, wanted, "{form}");
    }
}

/// Every form that lets the audit's failure through is found.
///
/// Scenario: the audit's `if` is replaced by each form that lets a failure
/// through, as for the self-check.
///
/// Expected behavior:
/// - each form is one finding, the audit's step changed, at its line.
#[test]
fn every_form_that_lets_the_audit_s_failure_through_is_found() {
    let wanted = [changed("advisories", "Audit the site's lockfile")];
    let block = audit_block();
    for form in FORMS {
        let found = planted(
            block,
            &format!("{INDENT}{}\n", form.replace("{}", "pnpm --dir site audit")),
        );

        assert_eq!(found, wanted, "{form}");
    }
}

/// An audit swallowed inside the condition of its `if` is found.
///
/// Scenario: the audit's condition is given a subshell that ends true.
///
/// Expected behavior:
/// - one finding, the audit's step changed, at its line.
#[test]
fn an_audit_swallowed_inside_the_condition_of_its_if_is_found() {
    let found = planted(
        "          if ! pnpm --dir site audit; then\n",
        "          if ! (pnpm --dir site audit || true); then\n",
    );

    assert_eq!(found, [changed("advisories", "Audit the site's lockfile")]);
}

/// A form whose branch fails is still not its held step's script.
///
/// Scenario: the audit written as `|| { …; exit 1; }`, and the self-check
/// written inside a negated `if` that exits.
///
/// Expected behavior:
/// - the braced audit is one finding, the audit's step changed;
/// - the negated self-check is one finding, the scan's step changed.
#[test]
fn a_form_whose_branch_fails_is_still_not_its_required_line() {
    let braced = planted(
        audit_block(),
        "          pnpm --dir site audit || { echo it failed; exit 1; }\n",
    );
    let negated = planted(
        &format!("{INDENT}{CANARY}\n"),
        &format!("{INDENT}if ! {CANARY}; then echo it failed; exit 1; fi\n"),
    );

    assert_eq!(braced, [changed("advisories", "Audit the site's lockfile")]);
    assert_eq!(
        negated,
        [changed(
            "verify",
            "Scan the change's commits and messages for secrets"
        )]
    );
}
