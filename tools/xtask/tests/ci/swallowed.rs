// SPDX-License-Identifier: Apache-2.0
//! The forms that let the failure of the secret scan's self-check or of the
//! site's audit through, each still a finding: each is planted around the
//! command in a copy of the workflow, and the command's required line is
//! gone, at the step's line, beside a finding for the line that names it in
//! another form. A form whose own branch fails is no required line either.

use xtask::ci::shape::findings;

/// The repository's workflow, as committed.
const CI: &str = include_str!("../../../../.github/workflows/ci.yml");

const PATH: &str = ".github/workflows/ci.yml";

/// The self-check, as the workflow runs it.
const CANARY: &str = "bash .github/secrets-canary.sh \"$RUNNER_TEMP/canary\" \"${strict[@]}\"";

/// The scanner's arguments, the required line before the self-check.
const STRICT: &str = "strict=(--redact --ignore-gitleaks-allow --gitleaks-ignore-path \"$waivers\" --config .github/betterleaks.toml)";

/// The scans, the required line after the self-check.
const SCAN: &str = "if ! betterleaks git . \"${strict[@]}\" --log-opts=\"--diff-merges=first-parent $range\" || ! betterleaks dir \"$messages\" \"${strict[@]}\"; then";

/// The audit's required line, and the one before it.
const AUDIT: &str = "if ! pnpm --dir site audit; then";
const DENY: &str = "cargo deny --config deny.toml check advisories";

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

/// What the shape says of a required line of `job` that is gone, after the
/// one before it.
fn gone(job: &str, wanted: &str, after: &str) -> String {
    format!(
        "The job `{job}` does not run `{wanted}` at the top level of a step that always runs, after `{after}`, so the failure that line would give may not fail the run."
    )
}

/// What the shape says of a line of `job` that names `name` in another form.
fn named(job: &str, name: &str, text: &str) -> String {
    format!(
        "A line of the job `{job}` names `{name}` and is not a line that `REQUIRED` holds there: `{text}`."
    )
}

/// The planted form's line that names the command, as the shape reads it: its
/// last line, which is the command's own unless the form is `set +e`, where
/// the line is the required line itself after a line that voids it.
fn naming(form: &str, command: &str) -> Option<String> {
    let text = form.replace("{}", command);
    let last = text.lines().last().unwrap_or_default().trim().to_owned();
    (last != command).then_some(last)
}

#[test]
fn every_form_that_lets_the_self_check_s_failure_through_is_found() {
    let step = line_of("      - name: Scan the change's commits and messages for secrets");
    for form in FORMS {
        let found = planted(
            &format!("{INDENT}{CANARY}\n"),
            &format!("{INDENT}{}\n", form.replace("{}", CANARY)),
        );
        let mut wanted = vec![(step, gone("verify", CANARY, STRICT))];
        // From `set +e` on, the step stops on no failure: the scan after it is
        // gone too.
        if form.starts_with("set +e") {
            wanted.push((step, gone("verify", SCAN, CANARY)));
        }
        if let Some(text) = naming(form, CANARY) {
            wanted.push((step, named("verify", ".github/secrets-canary.sh", &text)));
        }

        assert_eq!(found, wanted, "{form}");
    }
}

#[test]
fn every_form_that_lets_the_audit_s_failure_through_is_found() {
    let step = line_of("      - name: Audit the site's lockfile");
    let block = audit_block();
    for form in FORMS {
        let found = planted(
            block,
            &format!("{INDENT}{}\n", form.replace("{}", "pnpm --dir site audit")),
        );
        let text = form.replace("{}", "pnpm --dir site audit");
        let last = text.lines().last().unwrap_or_default().trim().to_owned();

        assert_eq!(
            found,
            [
                (step, gone("advisories", AUDIT, DENY)),
                (step, named("advisories", "pnpm", &last)),
            ],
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
    let step = line_of("      - name: Audit the site's lockfile");

    assert_eq!(
        found,
        [
            (step, gone("advisories", AUDIT, DENY)),
            (
                step,
                named(
                    "advisories",
                    "pnpm",
                    "if ! (pnpm --dir site audit || true); then"
                )
            ),
        ]
    );
}

#[test]
fn a_form_whose_branch_fails_is_still_not_its_required_line() {
    let block = audit_block();
    let step = line_of("      - name: Audit the site's lockfile");
    let braced = planted(
        block,
        "          pnpm --dir site audit || { echo it failed; exit 1; }\n",
    );
    let negated = planted(
        &format!("{INDENT}{CANARY}\n"),
        &format!("{INDENT}if ! {CANARY}; then echo it failed; exit 1; fi\n"),
    );
    let scan = line_of("      - name: Scan the change's commits and messages for secrets");

    assert_eq!(
        braced,
        [
            (step, gone("advisories", AUDIT, DENY)),
            (
                step,
                named(
                    "advisories",
                    "pnpm",
                    "pnpm --dir site audit || { echo it failed; exit 1; }"
                )
            ),
        ]
    );
    assert_eq!(
        negated,
        [
            (scan, gone("verify", CANARY, STRICT)),
            (
                scan,
                named(
                    "verify",
                    ".github/secrets-canary.sh",
                    &format!("if ! {CANARY}; then echo it failed; exit 1; fi")
                )
            ),
        ]
    );
}
