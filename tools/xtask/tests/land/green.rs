// SPDX-License-Identifier: Apache-2.0
//! Check 5: `ci-ok` passed on the head, in the pull request's own run of
//! the workflow that started last.
//!
//! The runs and the jobs are what the two calls printed for real commits: a
//! head with one red run, a head whose green run was followed by a
//! cancelled one, and a commit whose run was still going, which then had no
//! job `ci-ok`. Made by hand from those: the still-going run joined to a
//! green run of the same head (the one recorded was a push's, so its event
//! is changed); two runs whose order by start is the reverse of their ids',
//! from a recorded run whose second attempt started hours after it was
//! made; and a run by hand, or of another workflow, beside a pull request's.

use xtask::finding::Exit;

use crate::fake::{exits, run};
use crate::{HEAD, JOBS_GREEN, LAND, key, landable, refusal};

/// Where every refusal of `ci-ok` is placed.
const PLACE: &str = ".github/workflows/ci.yml:1";

/// The jobs of a red run: `verify` failed, and so did `ci-ok`.
const JOBS_RED: &str = r#"{"conclusion":"success","name":"plan"}
{"conclusion":"failure","name":"verify"}
{"conclusion":"success","name":"kept"}
{"conclusion":"success","name":"advisories"}
{"conclusion":"skipped","name":"rules"}
{"conclusion":"skipped","name":"walk"}
{"conclusion":"failure","name":"ci-ok"}
"#;

/// The jobs of a cancelled run: every job cancelled but `ci-ok`, which
/// always runs, and failed.
const JOBS_CANCELLED: &str = r#"{"conclusion":"cancelled","name":"plan"}
{"conclusion":"failure","name":"ci-ok"}
{"conclusion":"cancelled","name":"verify"}
{"conclusion":"cancelled","name":"kept"}
{"conclusion":"cancelled","name":"rules"}
{"conclusion":"cancelled","name":"advisories"}
{"conclusion":"cancelled","name":"walk"}
"#;

/// Returns one run as the call of [`key::RUNS`] prints it.
fn a_run(id: u64, workflow: &str, event: &str, started: &str, ended: Option<&str>) -> String {
    let (conclusion, status) = ended.map_or_else(
        || ("null".to_owned(), "in_progress"),
        |conclusion| (format!("\"{conclusion}\""), "completed"),
    );
    format!(
        "{{\"conclusion\":{conclusion},\"event\":\"{event}\",\"id\":{id},\"path\":\".github/workflows/{workflow}.yml\",\"run_started_at\":\"2026-01-05T{started}Z\",\"status\":\"{status}\"}}\n"
    )
}

/// Returns a run of `ci.yml` that the pull request started.
fn ci(id: u64, started: &str, ended: Option<&str>) -> String {
    a_run(id, "ci", "pull_request", started, ended)
}

/// Returns the finding that `ci-ok` is red in the run `id`.
fn red(id: u64) -> String {
    refusal(
        PLACE,
        &format!("`ci-ok` is red on the head `{HEAD}` of the pull request #12, in the run {id}."),
        &format!(
            "Read its failed steps with `gh run view {id} --log-failed`, mend the change, and have what moved read before a record names the head."
        ),
    )
}

/// A red `ci-ok` is refused, with the command that reads its failed steps.
///
/// Scenario: the machine on which the pull request merges, but the one run
/// of `ci.yml` on its head failed: its job `verify` failed, and `ci-ok` with
/// it.
///
/// Expected behavior:
/// - `land` exits 1;
/// - it prints one finding at the workflow that says `ci-ok` is red on the
///   head, in that run, with the command that reads the run's failed steps;
/// - nothing is merged.
#[test]
fn a_red_ci_ok_is_refused_with_the_command_that_reads_its_failed_steps() {
    let fake = landable()
        .answering(key::RUNS, exits(0, &ci(101, "10:00:00", Some("failure"))))
        .answering("actions/runs/101/jobs", exits(0, JOBS_RED));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [red(101)]);
    assert!(!fake.ran(key::MERGE));
}

/// A cancelled run after a green one is refused as cancelled, never as red, with the command that runs it again.
///
/// Scenario: the machine on which the pull request merges, but its head
/// holds two runs of `ci.yml`: one that passed, and a later one that was
/// cancelled, whose job `ci-ok` failed, as it does in a cancelled run.
///
/// Expected behavior:
/// - `land` exits 1;
/// - it prints one finding at the workflow that says `ci-ok` did not pass
///   on the head because its latest run, the later one, was cancelled, with
///   the command that runs that run again;
/// - the jobs of the earlier, green run are never read;
/// - nothing is merged.
#[test]
fn a_cancelled_run_after_a_green_one_is_refused_as_cancelled_with_the_command_that_runs_it_again() {
    let runs = [
        a_run(
            103,
            "semantic",
            "pull_request",
            "11:06:03",
            Some("cancelled"),
        ),
        ci(102, "11:06:03", Some("cancelled")),
        ci(101, "10:00:00", Some("success")),
        a_run(100, "semantic", "pull_request", "10:00:00", Some("success")),
    ]
    .concat();
    let fake = landable()
        .answering(key::RUNS, exits(0, &runs))
        .answering("actions/runs/102/jobs", exits(0, JOBS_CANCELLED));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [refusal(
            PLACE,
            &format!(
                "`ci-ok` did not pass on the head `{HEAD}` of the pull request #12: its latest run, 102, was cancelled."
            ),
            "Run it again, and wait for it: `gh run rerun 102`."
        )]
    );
    assert!(!fake.ran("actions/runs/101/jobs"));
    assert!(!fake.ran(key::MERGE));
}

/// A run still going after a green one is not yet green.
///
/// Scenario: the machine on which the pull request merges, but its head
/// holds two runs of `ci.yml`: one that passed, and a later one that is
/// still going, which has no job `ci-ok` yet.
///
/// Expected behavior:
/// - `land` exits 1;
/// - it prints one finding at the workflow that says `ci-ok` is still
///   running on the head, in the later run, with the command that waits for
///   it;
/// - no run's jobs are read, the green run's among them;
/// - nothing is merged.
#[test]
fn a_run_still_going_after_a_green_one_is_not_yet_green() {
    let runs = [
        ci(101, "10:00:00", Some("success")),
        ci(102, "11:06:03", None),
    ]
    .concat();
    let fake = landable().answering(key::RUNS, exits(0, &runs));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [refusal(
            PLACE,
            &format!(
                "`ci-ok` is still running on the head `{HEAD}` of the pull request #12, in the run 102."
            ),
            "Wait for it: `gh run watch 102`."
        )]
    );
    assert!(!fake.ran("/jobs?filter=latest"));
    assert!(!fake.ran(key::MERGE));
}

/// A head with no run of `ci.yml` that its pull request started has not run `ci-ok`.
///
/// Scenario: the machine on which the pull request merges, with the runs of
/// its head replaced. What varies is the runs: none at all; a green run of
/// another workflow alone; and two green runs of `ci.yml` that the pull
/// request did not start, one by hand and one of the schedule.
///
/// Expected behavior:
/// - each exits 1 with one finding at the workflow that says `ci-ok` has not
///   run on the head, with the command that watches the pull request's
///   checks;
/// - none is merged.
#[test]
fn a_head_with_no_run_that_its_pull_request_started_has_not_run_ci_ok() {
    let by_others = [
        a_run(104, "ci", "workflow_dispatch", "12:00:00", Some("success")),
        a_run(105, "ci", "schedule", "12:30:00", Some("success")),
    ]
    .concat();
    for runs in [
        String::new(),
        a_run(100, "semantic", "pull_request", "10:00:00", Some("success")),
        by_others,
    ] {
        let fake = landable().answering(key::RUNS, exits(0, &runs));

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings, "{runs}");
        assert_eq!(
            run.out,
            [refusal(
                PLACE,
                &format!("`ci-ok` has not run on the head `{HEAD}` of the pull request #12."),
                "Wait for the pull request's run to start: `gh pr checks 12 --watch`."
            )]
        );
        assert!(!fake.ran(key::MERGE), "{runs}");
    }
}

/// The run that started last decides, whatever its id.
///
/// Scenario: the machine on which the pull request merges, whose head holds
/// two runs of `ci.yml`; the run with the smaller id started last, as a run
/// that was made first and started again later does. What varies is which
/// of the two passed.
///
/// Expected behavior:
/// - where the run that started last passed and the other failed, `land`
///   exits 0 and asks for the merge;
/// - where the run that started last failed and the other passed, `land`
///   exits 1 with the finding that `ci-ok` is red in that run, and nothing
///   is merged.
#[test]
fn the_run_that_started_last_decides_whatever_its_id() {
    let passed_last = [
        ci(102, "10:30:00", Some("failure")),
        ci(101, "15:07:06", Some("success")),
    ];
    let fake = landable().answering(key::RUNS, exits(0, &passed_last.concat()));

    let landed = run(LAND, &fake);

    assert_eq!(landed.exit, Exit::Clean);
    assert!(fake.ran(key::MERGE));

    let failed_last = [
        ci(102, "10:30:00", Some("success")),
        ci(101, "15:07:06", Some("failure")),
    ];
    let fake = landable()
        .answering(key::RUNS, exits(0, &failed_last.concat()))
        .answering("actions/runs/101/jobs", exits(0, JOBS_RED))
        .answering("actions/runs/102/jobs", exits(0, JOBS_GREEN));

    let refused = run(LAND, &fake);

    assert_eq!(refused.exit, Exit::Findings);
    assert_eq!(refused.out, [red(101)]);
    assert!(!fake.ran(key::MERGE));
}

/// A green `ci-ok` of another workflow, or of a run by hand, does not stand in for the pull request's red one.
///
/// Scenario: the machine on which the pull request merges, whose head holds
/// a red run of `ci.yml` that the pull request started, and a later green
/// run whose jobs hold a `ci-ok` that passed. What varies is the later run:
/// one of another workflow; and one of `ci.yml` started by hand.
///
/// Expected behavior:
/// - each exits 1 with the finding that `ci-ok` is red in the pull
///   request's run;
/// - the later run's jobs are never read;
/// - neither is merged.
#[test]
fn a_green_ci_ok_of_another_workflow_or_of_a_run_by_hand_does_not_stand_in() {
    for later in [
        a_run(103, "semantic", "pull_request", "11:00:00", Some("success")),
        a_run(103, "ci", "workflow_dispatch", "11:00:00", Some("success")),
    ] {
        let runs = [later, ci(101, "10:00:00", Some("failure"))].concat();
        let fake = landable()
            .answering(key::RUNS, exits(0, &runs))
            .answering("actions/runs/101/jobs", exits(0, JOBS_RED))
            .answering("actions/runs/103/jobs", exits(0, JOBS_GREEN));

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings, "{runs}");
        assert_eq!(run.out, [red(101)]);
        assert!(!fake.ran("actions/runs/103/jobs"), "{runs}");
        assert!(!fake.ran(key::MERGE), "{runs}");
    }
}
