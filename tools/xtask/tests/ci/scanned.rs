// SPDX-License-Identifier: Apache-2.0
//! The secret scan's self-check runs before the scan it proves, in the same
//! job, as the held scan step states it: the workflow as committed holds it,
//! and the self-check taken out, moved after the scan, or written in a
//! comment is the scan's step changed.

use xtask::ci::shape::findings;

/// The repository's workflow, as committed.
const CI: &str = include_str!("../../../../.github/workflows/ci.yml");

const PATH: &str = ".github/workflows/ci.yml";

/// The line of the workflow that runs the self-check.
const CANARY: &str =
    "          bash .github/secrets-canary.sh \"$RUNNER_TEMP/canary\" \"${strict[@]}\"\n";

/// The end of the scan, after which the self-check proves nothing.
const SCANNED: &str =
    "            exit 1\n          fi\n\n      # Every stage over the whole workspace";

/// The scan's held step.
const SCAN: &str = "Scan the change's commits and messages for secrets";

/// The line and the message of each finding of `text`.
fn found(text: &str) -> Vec<(u32, String)> {
    findings(PATH, text)
        .into_iter()
        .map(|finding| (finding.line, finding.message))
        .collect()
}

/// What the shape says of the scan's step changed, at its line.
fn changed() -> Vec<(u32, String)> {
    let line = CI
        .lines()
        .position(|line| line == format!("      - name: {SCAN}"))
        .and_then(|at| u32::try_from(at + 1).ok())
        .unwrap_or(0);
    vec![(
        line,
        format!(
            "The step `{SCAN}` of the job `verify` runs another script than the one `REQUIRED` states, so a failure of what it judges may not fail the run."
        ),
    )]
}

/// The workflow, as committed, runs the secret scan's self-check before its
/// scan.
///
/// Scenario: `.github/workflows/ci.yml` as committed, with its line that runs
/// the self-check and the end of its scan.
///
/// Expected behavior:
/// - the self-check's line is in the workflow once;
/// - the end of the scan is in the workflow once;
/// - the workflow gives no finding, so the held scan step stands as `REQUIRED`
///   states it, the self-check first.
#[test]
fn the_workflow_runs_the_self_check_before_its_scan() {
    assert_eq!(CI.matches(CANARY).count(), 1);
    assert_eq!(CI.matches(SCANNED).count(), 1);
    assert_eq!(found(CI), Vec::new());
}

/// A scan whose self-check is taken out is found.
///
/// Scenario: the self-check's line is taken out of the held scan step.
///
/// Expected behavior:
/// - one finding, the scan's step changed, at its line.
#[test]
fn a_scan_whose_self_check_is_taken_out_is_found() {
    let removed = CI.replacen(CANARY, "", 1);

    assert_eq!(found(&removed), changed());
}

/// A scan whose self-check runs after it is found.
///
/// Scenario: the self-check's line is moved after the scan, in the same
/// step.
///
/// Expected behavior:
/// - the self-check stands after the scan's `fi`;
/// - one finding, the scan's step changed, at its line.
#[test]
fn a_scan_whose_self_check_runs_after_it_is_found() {
    let moved = CI.replacen(CANARY, "", 1).replacen(
        SCANNED,
        &SCANNED.replacen("fi\n", &format!("fi\n{CANARY}"), 1),
        1,
    );

    assert!(moved.contains(&format!("          fi\n{CANARY}")));
    assert_eq!(found(&moved), changed());
}

/// A self-check written in a comment is not run.
///
/// Scenario: the self-check's line is made a comment, and in another copy
/// is written after `echo checked #`.
///
/// Expected behavior:
/// - the comment is one finding, the scan's step changed;
/// - the line after `echo` is one finding, the scan's step changed.
#[test]
fn a_self_check_written_in_a_comment_is_not_run() {
    let commented = CI.replacen(CANARY, &CANARY.replacen("bash", "# bash", 1), 1);
    let trailing = CI.replacen(
        CANARY,
        "          echo checked # bash .github/secrets-canary.sh \"$RUNNER_TEMP/canary\"\n",
        1,
    );

    assert_eq!(found(&commented), changed());
    assert_eq!(found(&trailing), changed());
}
