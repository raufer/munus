// SPDX-License-Identifier: Apache-2.0
//! The commands whose failure is a verdict, held to their required lines:
//! the workflow as committed holds each, and each way past them that was
//! planted against the earlier rules, a form that no list foresaw, is now a
//! finding, as the line gone, the line in a step that may not run it, or a
//! second line beside the real one.

use xtask::ci::shape::findings;

/// The repository's workflow, as committed.
const CI: &str = include_str!("../../../../.github/workflows/ci.yml");

const PATH: &str = ".github/workflows/ci.yml";

const STRICT: &str = "strict=(--redact --ignore-gitleaks-allow --gitleaks-ignore-path \"$waivers\" --config .github/betterleaks.toml)";
const CANARY: &str = "bash .github/secrets-canary.sh \"$RUNNER_TEMP/canary\" \"${strict[@]}\"";
const SCAN: &str = "if ! betterleaks git . \"${strict[@]}\" --log-opts=\"--diff-merges=first-parent $range\" || ! betterleaks dir \"$messages\" \"${strict[@]}\"; then";
const VERIFY: &str = "cargo xtask verify --all --base \"$AGAINST\" | tee \"$RUNNER_TEMP/findings\"";
const DENY: &str = "cargo deny --config deny.toml check advisories";
const AUDIT: &str = "if ! pnpm --dir site audit; then";
const PLAN: &str = "target/debug/xtask ci plan --event \"$EVENT\" --ref \"$REF\" --base \"$BASE\" | tee -a \"$GITHUB_OUTPUT\" \"$GITHUB_STEP_SUMMARY\"";
const VERDICT: &str = "\"$RUNNER_TEMP/judge\" ci verdict --due \"$DUE\" --jobs \"$RUNNER_TEMP/ci-ok/jobs.json\" > \"$RUNNER_TEMP/ci-ok/verdict.txt\" 2>&1 || status=$?";

/// The canary's line as the workflow writes it.
const CANARY_LINE: &str =
    "          bash .github/secrets-canary.sh \"$RUNNER_TEMP/canary\" \"${strict[@]}\"\n";

/// The steps' first lines, by which a finding's line is known.
const SCAN_STEP: &str = "      - name: Scan the change's commits and messages for secrets";
const AUDIT_STEP: &str = "      - name: Audit the site's lockfile";
const JUDGE_STEP: &str = "      - name: Judge the run";

/// The line and message of each finding of the workflow with each `old`
/// replaced by its `new`, once.
fn planted(edits: &[(&str, &str)]) -> Vec<(u32, String)> {
    let mut text = CI.to_owned();
    for (old, new) in edits {
        assert_eq!(text.matches(old).count(), 1, "{old}");
        text = text.replacen(old, new, 1);
    }
    findings(PATH, &text)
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

/// What the shape says of a required line of `job` that is gone, at `line`.
fn gone(line: &str, job: &str, wanted: &str, after: Option<&str>) -> (u32, String) {
    let after = after.map_or_else(String::new, |after| format!(", after `{after}`"));
    (
        line_of(line),
        format!(
            "The job `{job}` does not run `{wanted}` at the top level of a step that always runs{after}, so the failure that line would give may not fail the run."
        ),
    )
}

/// What the shape says of a line of `job` that names `name` in another form.
fn named(line: &str, job: &str, name: &str, text: &str) -> (u32, String) {
    (
        line_of(line),
        format!(
            "A line of the job `{job}` names `{name}` and is not a line that `REQUIRED` holds there: `{text}`."
        ),
    )
}

/// The canary's line given another form, `{}` being the canary.
fn canary_as(form: &str) -> Vec<(u32, String)> {
    planted(&[(
        CANARY_LINE,
        &format!("          {}\n", form.replace("{}", CANARY)),
    )])
}

#[test]
fn the_workflow_holds_every_required_line() {
    assert_eq!(findings(PATH, CI), Vec::new());
}

#[test]
fn the_self_check_in_any_other_form_is_its_line_gone() {
    let wanted = gone(SCAN_STEP, "verify", CANARY, Some(STRICT));
    for form in [
        "echo {}",
        ": {}",
        "false && {}",
        "{} &",
        "! {}",
        "{} && true",
        "{} \\\n            || true",
        "if false; then\n            {}\n          fi",
        "never() {\n            {}\n          }",
        "cat <<'EOF'\n          {}\n          EOF",
    ] {
        let found = canary_as(form);

        assert!(found.contains(&wanted), "{form}: {found:?}");
    }
}

#[test]
fn a_hollow_copy_beside_the_real_self_check_is_found() {
    let found = canary_as("{}\n          if false; then\n            {}\n          fi");

    assert_eq!(
        found,
        [named(
            SCAN_STEP,
            "verify",
            ".github/secrets-canary.sh",
            CANARY
        )]
    );
}

#[test]
fn the_audit_in_any_other_form_or_a_step_that_may_not_run_is_found() {
    let audit_line = "          if ! pnpm --dir site audit; then\n";
    let wanted = gone(AUDIT_STEP, "advisories", AUDIT, Some(DENY));
    for form in [
        "if ! pnpm --dir site audit --prod; then",
        "if ! pnpm --dir site audit --audit-level critical; then",
        "if ! pnpm --dir site audit --ignore GHSA-w5hq-g745-h8pq; then",
        "if ! pnpm --dir tools audit; then",
        "if pnpm --dir site audit; then",
    ] {
        let found = planted(&[(audit_line, &format!("          {form}\n"))]);

        assert!(found.contains(&wanted), "{form}: {found:?}");
    }
    let skipped = planted(&[(
        "      - name: Audit the site's lockfile\n",
        "      - name: Audit the site's lockfile\n        if: false\n",
    )]);
    let hollow = planted(&[(audit_line, "          if false; then\n")]);

    assert!(skipped.contains(&wanted), "{skipped:?}");
    assert!(
        hollow.contains(&gone("  advisories:", "advisories", AUDIT, Some(DENY))),
        "{hollow:?}"
    );
}

#[test]
fn an_if_whose_branch_does_not_exit_is_found() {
    let found = planted(&[(
        "            exit 1\n          fi\n\n  # The rules",
        "          fi\n\n  # The rules",
    )]);

    assert_eq!(
        found,
        [(
            line_of(AUDIT_STEP),
            format!(
                "The branch of `{AUDIT}` in the job `advisories` does not run `exit 1`, so the failure it tests passes."
            )
        )]
    );
}

#[test]
fn a_judging_command_let_through_or_given_another_argument_is_its_line_gone() {
    let cases = [
        (
            "        run: cargo xtask verify --all --base \"$AGAINST\" | tee \"$RUNNER_TEMP/findings\"\n",
            "        run: cargo xtask verify --all --base \"$AGAINST\" | tee \"$RUNNER_TEMP/findings\" || true\n",
            gone(
                "      - name: Verify every stage, the change against its base",
                "verify",
                VERIFY,
                Some(SCAN),
            ),
        ),
        (
            "        run: cargo xtask verify --all --base \"$AGAINST\" | tee \"$RUNNER_TEMP/findings\"\n",
            "        run: cargo xtask verify --fast --base \"$AGAINST\" | tee \"$RUNNER_TEMP/findings\"\n",
            gone(
                "      - name: Verify every stage, the change against its base",
                "verify",
                VERIFY,
                Some(SCAN),
            ),
        ),
        (
            "        run: cargo xtask ci shape\n",
            "        run: cargo xtask ci shape || true\n",
            gone(
                "      - name: Hold the workflows to their shape",
                "verify",
                "cargo xtask ci shape",
                Some("cargo xtask doctor"),
            ),
        ),
        (
            "        run: cargo deny --config deny.toml check advisories\n",
            "        run: cargo deny --config deny.toml check advisories || true\n",
            gone(
                "      - name: Check the advisories",
                "advisories",
                DENY,
                None,
            ),
        ),
        (
            "        run: cargo deny --config deny.toml check advisories\n",
            "        run: cargo deny check advisories\n",
            gone(
                "      - name: Check the advisories",
                "advisories",
                DENY,
                None,
            ),
        ),
        (
            "            || ! betterleaks dir \"$messages\" \"${strict[@]}\"; then\n",
            "            || ! betterleaks dir \"$messages\" \"${strict[@]}\" && false; then\n",
            gone(SCAN_STEP, "verify", SCAN, Some(CANARY)),
        ),
        (
            "        run: zizmor --offline --config .github/zizmor.yml .\n",
            "        run: zizmor --offline --config .github/zizmor.yml . || true\n",
            gone(
                "      - name: Lint the workflows",
                "verify",
                "zizmor --offline --config .github/zizmor.yml .",
                Some("cargo xtask ci shape"),
            ),
        ),
        (
            "        run: target/debug/xtask ci plan --event \"$EVENT\" --ref \"$REF\" --base \"$BASE\" | tee -a \"$GITHUB_OUTPUT\" \"$GITHUB_STEP_SUMMARY\"\n",
            "        run: target/debug/xtask ci plan --event \"$EVENT\" --ref \"$REF\" | tee -a \"$GITHUB_OUTPUT\" \"$GITHUB_STEP_SUMMARY\"\n",
            gone("      - name: Plan what the run is due", "plan", PLAN, None),
        ),
    ];
    for (old, new, wanted) in cases {
        let found = planted(&[(old, new)]);

        assert!(found.contains(&wanted), "{new}: {found:?}");
    }
}

#[test]
fn a_line_that_changes_how_the_step_runs_voids_the_lines_after_it() {
    let trapped = planted(&[(
        CANARY_LINE,
        &format!("          trap 'exit 0' EXIT\n{CANARY_LINE}"),
    )]);
    let piped = planted(&[(
        "        run: cargo xtask verify --all --base \"$AGAINST\" | tee \"$RUNNER_TEMP/findings\"\n",
        "        run: |\n          set +o pipefail\n          cargo xtask verify --all --base \"$AGAINST\" | tee \"$RUNNER_TEMP/findings\"\n",
    )]);
    let left = planted(&[(
        "          waivers=\"$RUNNER_TEMP/no-waivers\"\n",
        "          exit 0\n          waivers=\"$RUNNER_TEMP/no-waivers\"\n",
    )]);

    assert!(
        trapped.contains(&gone(SCAN_STEP, "verify", CANARY, Some(STRICT))),
        "{trapped:?}"
    );
    assert!(
        piped.contains(&gone(
            "      - name: Verify every stage, the change against its base",
            "verify",
            VERIFY,
            Some(SCAN)
        )),
        "{piped:?}"
    );
    assert!(
        left.contains(&gone(
            SCAN_STEP,
            "verify",
            STRICT,
            Some("zizmor --offline --config .github/zizmor.yml .")
        )),
        "{left:?}"
    );
}

#[test]
fn a_step_in_another_folder_or_a_job_on_another_condition_is_found() {
    let moved = planted(&[(
        "      - name: Hold the workflows to their shape\n        id: shape\n",
        "      - name: Hold the workflows to their shape\n        id: shape\n        working-directory: site\n",
    )]);
    let always = planted(&[(
        "    if: ${{ contains(needs.plan.outputs.due, 'advisories') }}\n",
        "    if: ${{ always() }}\n",
    )]);

    assert!(
        moved.contains(&gone(
            "      - name: Hold the workflows to their shape",
            "verify",
            "cargo xtask ci shape",
            Some("cargo xtask doctor")
        )),
        "{moved:?}"
    );
    assert_eq!(
        always,
        [(
            line_of("  advisories:"),
            "The job `advisories` runs on a condition other than the plan's, so a required line of it may not run.".to_owned()
        )]
    );
}

#[test]
fn the_verdict_keeps_its_status_by_its_one_exact_line_and_fails_by_it() {
    let swallowed = planted(&[(
        "> \"$RUNNER_TEMP/ci-ok/verdict.txt\" 2>&1 || status=$?\n",
        "> \"$RUNNER_TEMP/ci-ok/verdict.txt\" 2>&1 || status=0\n",
    )]);
    let reset = planted(&[(
        "> \"$RUNNER_TEMP/ci-ok/verdict.txt\" 2>&1 || status=$?\n",
        "> \"$RUNNER_TEMP/ci-ok/verdict.txt\" 2>&1 || status=$?\n          status=0\n",
    )]);
    let kept = planted(&[("          exit \"$status\"\n", "")]);

    assert!(
        swallowed.contains(&gone(JUDGE_STEP, "ci-ok", VERDICT, Some("status=0"))),
        "{swallowed:?}"
    );
    assert_eq!(reset, [named(JUDGE_STEP, "ci-ok", "status=", "status=0")]);
    assert_eq!(
        kept,
        [gone("  ci-ok:", "ci-ok", "exit \"$status\"", Some(VERDICT))]
    );
}
