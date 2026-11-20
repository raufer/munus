// SPDX-License-Identifier: Apache-2.0
//! The secret scan's self-check and the site's audit cannot be let through:
//! each form of letting a failure pass, planted around each of the two in a
//! copy of the workflow, is a finding at its step's line, and a form whose
//! failing branch fails is not.

use xtask::ci::shape::findings;

/// The repository's workflow, as committed.
const CI: &str = include_str!("../../../../.github/workflows/ci.yml");

const PATH: &str = ".github/workflows/ci.yml";

/// The self-check, as the workflow runs it.
const CANARY: &str = "bash .github/secrets-canary.sh \"$RUNNER_TEMP/canary\" \"${strict[@]}\"";

/// The indent of a script's lines in the workflow.
const INDENT: &str = "          ";

/// The forms that let a command's failure through, each with what the
/// finding says of it; `{}` is the command.
const FORMS: [(&str, &str); 6] = [
    ("{} || true", "`||` runs a branch that does not fail"),
    ("{} || :", "`||` runs a branch that does not fail"),
    (
        "{} || echo it failed",
        "`||` runs a branch that does not fail",
    ),
    (
        "({}; true)",
        "it runs in a subshell with a command after it",
    ),
    ("set +e\n          {}", "`set +e` comes before it"),
    (
        "if {}; then echo it passed; fi",
        "it is the condition of an `if` whose branch for its failure does not fail",
    ),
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

/// The line, from 1, of the workflow's line `line`.
fn line_of(line: &str) -> u32 {
    CI.lines()
        .position(|each| each == line)
        .and_then(|at| u32::try_from(at + 1).ok())
        .unwrap_or(0)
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

#[test]
fn every_form_that_lets_the_self_check_s_failure_through_is_found() {
    let step = line_of("      - name: Scan the change's commits and messages for secrets");
    for (form, said) in FORMS {
        let found = planted(
            &format!("{INDENT}{CANARY}\n"),
            &format!("{INDENT}{}\n", form.replace("{}", CANARY)),
        );

        assert_eq!(
            found,
            [(
                step,
                format!(
                    "A step of `verify` runs `.github/secrets-canary.sh` so that its failure does not fail the step: {said}."
                )
            )],
            "{form}"
        );
    }
}

#[test]
fn every_form_that_lets_the_audit_s_failure_through_is_found() {
    let step = line_of("      - name: Audit the site's lockfile");
    let block = audit_block();
    for (form, said) in FORMS {
        let found = planted(
            block,
            &format!("{INDENT}{}\n", form.replace("{}", "pnpm --dir site audit")),
        );

        assert_eq!(
            found,
            [(
                step,
                format!(
                    "A step of `advisories` runs `pnpm audit` so that its failure does not fail the step: {said}."
                )
            )],
            "{form}"
        );
    }
}

#[test]
fn an_audit_swallowed_inside_the_condition_of_its_if_is_found() {
    let found = planted(
        "          if ! pnpm --dir site audit; then\n",
        "          if ! (pnpm --dir site audit || true); then\n",
    );

    assert_eq!(
        found,
        [(
            line_of("      - name: Audit the site's lockfile"),
            "A step of `advisories` runs `pnpm audit` so that its failure does not fail the step: `||` runs a branch that does not fail.".to_owned()
        )]
    );
}

#[test]
fn a_form_whose_branch_for_the_failure_fails_is_no_finding() {
    let block = audit_block();
    let braced = planted(
        block,
        "          pnpm --dir site audit || { echo it failed; exit 1; }\n",
    );
    let otherwise = planted(
        block,
        "          if pnpm --dir site audit; then\n            echo it passed\n          else\n            exit 1\n          fi\n",
    );
    let negated = planted(
        &format!("{INDENT}{CANARY}\n"),
        &format!("{INDENT}if ! {CANARY}; then echo it failed; exit 1; fi\n"),
    );

    assert_eq!(braced, Vec::new());
    assert_eq!(otherwise, Vec::new());
    assert_eq!(negated, Vec::new());
}
