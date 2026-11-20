// SPDX-License-Identifier: Apache-2.0
//! The secret scan's self-check runs before the scan it proves, in the same
//! job: the workflow as committed holds it, and the self-check taken out, or
//! moved after the scan, is a finding at the scanning step's line.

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

/// The step that scans.
const STEP: &str = "      - name: Scan the change's commits and messages for secrets";

/// The line and the message of each finding of `text`.
fn found(text: &str) -> Vec<(u32, String)> {
    findings(PATH, text)
        .into_iter()
        .map(|finding| (finding.line, finding.message))
        .collect()
}

/// What the workflow's shape says of a scan with no self-check before it,
/// at the scanning step's line.
fn unproved() -> Vec<(u32, String)> {
    let line = CI
        .lines()
        .position(|line| line == STEP)
        .and_then(|at| u32::try_from(at + 1).ok())
        .unwrap_or(0);
    vec![(
        line,
        "The job `verify` scans for secrets before `.github/secrets-canary.sh` shows, in the same job, that the scanner finds what it must.".to_owned(),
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

    assert_eq!(found(&removed), unproved());
}

#[test]
fn a_scan_whose_self_check_runs_after_it_is_found() {
    let moved = CI.replacen(CANARY, "", 1).replacen(
        SCANNED,
        &SCANNED.replacen("fi\n", &format!("fi\n{CANARY}"), 1),
        1,
    );

    assert!(moved.contains(&format!("          fi\n{CANARY}")));
    assert_eq!(found(&moved), unproved());
}

#[test]
fn a_self_check_written_in_a_comment_is_not_run() {
    let commented = CI.replacen(CANARY, &CANARY.replacen("bash", "# bash", 1), 1);
    let trailing = CI.replacen(
        CANARY,
        "          echo checked # bash .github/secrets-canary.sh \"$RUNNER_TEMP/canary\"\n",
        1,
    );

    assert_eq!(found(&commented), unproved());
    assert_eq!(found(&trailing), unproved());
}
