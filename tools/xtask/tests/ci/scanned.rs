// SPDX-License-Identifier: Apache-2.0
//! The secret scan's self-check runs before the scan it proves, in the same
//! job, as the required lines hold it: the workflow as committed holds it,
//! and the self-check taken out or written in a comment is its line gone,
//! and moved after the scan leaves the scan out of its order.

use xtask::ci::shape::findings;

/// The repository's workflow, as committed.
const CI: &str = include_str!("../../../../.github/workflows/ci.yml");

const PATH: &str = ".github/workflows/ci.yml";

/// The line of the workflow that runs the self-check.
const CANARY: &str =
    "          bash .github/secrets-canary.sh \"$RUNNER_TEMP/canary\" \"${strict[@]}\"\n";

/// The scanner's arguments, the required line before the self-check.
const STRICT: &str = "strict=(--redact --ignore-gitleaks-allow --gitleaks-ignore-path \"$waivers\" --config .github/betterleaks.toml)";

/// The scans, as their one line reads.
const SCAN: &str = "if ! betterleaks git . \"${strict[@]}\" --log-opts=\"--diff-merges=first-parent $range\" || ! betterleaks dir \"$messages\" \"${strict[@]}\"; then";

/// The end of the scan, after which the self-check proves nothing.
const SCANNED: &str =
    "            exit 1\n          fi\n\n      # Every stage over the whole workspace";

/// The line and the message of each finding of `text`.
fn found(text: &str) -> Vec<(u32, String)> {
    findings(PATH, text)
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

/// What the shape says of a required line of `verify` that is gone, after
/// the one before it, at `line`.
fn gone(wanted: &str, after: &str, line: u32) -> Vec<(u32, String)> {
    vec![(
        line,
        format!(
            "The job `verify` does not run `{wanted}` at the top level of a step that always runs, after `{after}`, so the failure that line would give may not fail the run."
        ),
    )]
}

#[test]
fn the_workflow_runs_the_self_check_before_its_scan() {
    assert_eq!(CI.matches(CANARY).count(), 1);
    assert_eq!(CI.matches(SCANNED).count(), 1);
    assert_eq!(found(CI), Vec::new());
}

#[test]
fn a_scan_whose_self_check_is_taken_out_is_found() {
    let removed = CI.replacen(CANARY, "", 1);

    assert_eq!(
        found(&removed),
        gone(CANARY.trim(), STRICT, line_of("  verify:"))
    );
}

#[test]
fn a_scan_whose_self_check_runs_after_it_is_found() {
    let moved = CI.replacen(CANARY, "", 1).replacen(
        SCANNED,
        &SCANNED.replacen("fi\n", &format!("fi\n{CANARY}"), 1),
        1,
    );

    assert!(moved.contains(&format!("          fi\n{CANARY}")));
    assert_eq!(
        found(&moved),
        gone(
            SCAN,
            CANARY.trim(),
            line_of("      - name: Scan the change's commits and messages for secrets")
        )
    );
}

#[test]
fn a_self_check_written_in_a_comment_is_not_run() {
    let commented = CI.replacen(CANARY, &CANARY.replacen("bash", "# bash", 1), 1);
    let trailing = CI.replacen(
        CANARY,
        "          echo checked # bash .github/secrets-canary.sh \"$RUNNER_TEMP/canary\"\n",
        1,
    );

    assert_eq!(
        found(&commented),
        gone(CANARY.trim(), STRICT, line_of("  verify:"))
    );
    assert_eq!(
        found(&trailing),
        gone(CANARY.trim(), STRICT, line_of("  verify:"))
    );
}
