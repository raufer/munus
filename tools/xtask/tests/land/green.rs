// SPDX-License-Identifier: Apache-2.0
//! Check 5: `ci-ok` passed on the head, in a pull request's run of the
//! workflow on that commit, the one that started last.
//!
//! The runs and the jobs are what the two calls printed for real commits: a
//! head with one red run, a head whose green run was followed by a
//! cancelled one, and a pull request's head while its run was still going,
//! which then had no job `ci-ok`. Made by hand from those: the still-going
//! run joined to a green run of the same head; a run that waits; two runs
//! whose order by start is the reverse of their ids', from a recorded run
//! whose second attempt started hours after it was made; a run by hand, or
//! of another workflow, beside a pull request's; and every completed run
//! whose `ci-ok` neither succeeded nor failed, or whose status or
//! conclusion is a text that GitHub does not give today.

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

/// Returns one run as the call of [`key::RUNS`] prints it: its status, and
/// its conclusion where it has one.
fn a_run(
    id: u64,
    workflow: &str,
    event: &str,
    started: &str,
    status: &str,
    conclusion: Option<&str>,
) -> String {
    let conclusion = conclusion.map_or_else(|| "null".to_owned(), |ended| format!("\"{ended}\""));
    format!(
        "{{\"conclusion\":{conclusion},\"event\":\"{event}\",\"id\":{id},\"path\":\".github/workflows/{workflow}.yml\",\"run_started_at\":\"2026-01-05T{started}Z\",\"status\":\"{status}\"}}\n"
    )
}

/// Returns a completed run of `ci.yml` that a pull request started.
fn ci(id: u64, started: &str, conclusion: &str) -> String {
    a_run(
        id,
        "ci",
        "pull_request",
        started,
        "completed",
        Some(conclusion),
    )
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
        .answering(key::RUNS, exits(0, &ci(101, "10:00:00", "failure")))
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
            "completed",
            Some("cancelled"),
        ),
        ci(102, "11:06:03", "cancelled"),
        ci(101, "10:00:00", "success"),
        a_run(
            100,
            "semantic",
            "pull_request",
            "10:00:00",
            "completed",
            Some("success"),
        ),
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

/// A run that has not completed, after a green one, is not yet green, and the refusal says where it stands.
///
/// Scenario: the machine on which the pull request merges, but its head
/// holds two runs of `ci.yml`: one that passed, and a later one that has
/// not completed, which has no job `ci-ok` yet. What varies is where the
/// later run stands: `in_progress`, as a run still going was recorded;
/// `queued`; `waiting`; and `paused`, a status GitHub does not give today.
///
/// Expected behavior:
/// - each exits 1 with one finding at the workflow that says `ci-ok` has
///   not answered yet on the head, and where the later run stands;
/// - the move of the first three is the command that waits for the run; the
///   fourth says that `land` does not know the status, and its move is the
///   command that reads the run;
/// - no run's jobs are read, the green run's among them;
/// - none is merged.
#[test]
fn a_run_that_has_not_completed_after_a_green_one_is_not_yet_green() {
    let wait = "Wait for it: `gh run watch 102`.";
    let cases = [
        ("in_progress", "", wait),
        ("queued", "", wait),
        ("waiting", "", wait),
        (
            "paused",
            ", a status that `land` does not know",
            "Read where it stands with `gh run view 102`.",
        ),
    ];
    for (status, unknown, the_move) in cases {
        let runs = [
            ci(101, "10:00:00", "success"),
            a_run(102, "ci", "pull_request", "11:06:03", status, None),
        ]
        .concat();
        let fake = landable().answering(key::RUNS, exits(0, &runs));

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings, "{status}");
        assert_eq!(
            run.out,
            [refusal(
                PLACE,
                &format!(
                    "`ci-ok` has not answered yet on the head `{HEAD}` of the pull request #12: the run 102 is `{status}`{unknown}."
                ),
                the_move
            )]
        );
        assert!(!fake.ran("/jobs?filter=latest"), "{status}");
        assert!(!fake.ran(key::MERGE), "{status}");
    }
}

/// A completed run that was not cancelled passes only where its job `ci-ok` succeeded, and the refusal says how each concluded.
///
/// Scenario: the machine on which the pull request merges, whose head holds
/// one completed run of `ci.yml`. What varies is how the run concluded and
/// what its jobs hold of `ci-ok`: a run that succeeded whose `ci-ok` was
/// skipped; one that succeeded whose `ci-ok` was cancelled; one that
/// succeeded whose `ci-ok` has no conclusion; one that succeeded with no
/// job `ci-ok` at all; one that timed out, one that waits for someone to
/// act, and one that concluded `paused`, a text GitHub does not give today,
/// each with a `ci-ok` that was skipped; and one that timed out whose
/// `ci-ok` concluded `paused`.
///
/// Expected behavior:
/// - each exits 1 with one finding at the workflow that says `ci-ok` did
///   not pass on the head, how its latest run concluded, and how its job
///   `ci-ok` concluded, or that it has no conclusion, or is not among the
///   run's jobs;
/// - the move of each reads the run and runs it again, and never asks for
///   failed steps;
/// - none is merged.
#[test]
fn a_completed_run_that_was_not_cancelled_passes_only_where_its_job_ci_ok_succeeded() {
    let job = |conclusion: &str| format!("{{\"conclusion\":{conclusion},\"name\":\"ci-ok\"}}\n");
    let plan = "{\"conclusion\":\"success\",\"name\":\"plan\"}\n";
    let cases = [
        ("success", job("\"skipped\""), "concluded `skipped`"),
        ("success", job("\"cancelled\""), "concluded `cancelled`"),
        ("success", job("null"), "has no conclusion"),
        ("success", String::new(), "is not among its jobs"),
        ("timed_out", job("\"skipped\""), "concluded `skipped`"),
        ("action_required", job("\"skipped\""), "concluded `skipped`"),
        ("paused", job("\"skipped\""), "concluded `skipped`"),
        ("timed_out", job("\"paused\""), "concluded `paused`"),
    ];
    for (concluded, check, said) in cases {
        let fake = landable()
            .answering(key::RUNS, exits(0, &ci(101, "10:00:00", concluded)))
            .answering("actions/runs/101/jobs", exits(0, &format!("{plan}{check}")));

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings, "{concluded}: {check}");
        assert_eq!(
            run.out,
            [refusal(
                PLACE,
                &format!(
                    "`ci-ok` did not pass on the head `{HEAD}` of the pull request #12: its latest run, 101, concluded `{concluded}`, and its job `ci-ok` {said}."
                ),
                "Read what stopped it with `gh run view 101`, and run it again once that is mended: `gh run rerun 101`."
            )]
        );
        assert!(!fake.ran(key::MERGE), "{concluded}: {check}");
    }
}

/// A head with no run of `ci.yml` that a pull request started has not run `ci-ok`.
///
/// Scenario: the machine on which the pull request merges, with the runs of
/// its head replaced. What varies is the runs: none at all; a green run of
/// another workflow alone; and two green runs of `ci.yml` that no pull
/// request started, one by hand and one of the schedule.
///
/// Expected behavior:
/// - each exits 1 with one finding at the workflow that says `ci-ok` has not
///   run on the head, with the command that watches the pull request's
///   checks;
/// - none is merged.
#[test]
fn a_head_with_no_run_that_a_pull_request_started_has_not_run_ci_ok() {
    let by_others = [
        a_run(
            104,
            "ci",
            "workflow_dispatch",
            "12:00:00",
            "completed",
            Some("success"),
        ),
        a_run(
            105,
            "ci",
            "schedule",
            "12:30:00",
            "completed",
            Some("success"),
        ),
    ]
    .concat();
    for runs in [
        String::new(),
        a_run(
            100,
            "semantic",
            "pull_request",
            "10:00:00",
            "completed",
            Some("success"),
        ),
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
        ci(102, "10:30:00", "failure"),
        ci(101, "15:07:06", "success"),
    ];
    let fake = landable().answering(key::RUNS, exits(0, &passed_last.concat()));

    let landed = run(LAND, &fake);

    assert_eq!(landed.exit, Exit::Clean);
    assert!(fake.ran(key::MERGE));

    let failed_last = [
        ci(102, "10:30:00", "success"),
        ci(101, "15:07:06", "failure"),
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

/// A green `ci-ok` of another workflow, or of a run by hand, does not stand in for a pull request's red one.
///
/// Scenario: the machine on which the pull request merges, whose head holds
/// a red run of `ci.yml` that a pull request started, and a later green run
/// whose jobs hold a `ci-ok` that passed. What varies is the later run: one
/// of another workflow; and one of `ci.yml` started by hand.
///
/// Expected behavior:
/// - each exits 1 with the finding that `ci-ok` is red in the pull
///   request's run;
/// - the later run's jobs are never read;
/// - neither is merged.
#[test]
fn a_green_ci_ok_of_another_workflow_or_of_a_run_by_hand_does_not_stand_in() {
    for later in [
        a_run(
            103,
            "semantic",
            "pull_request",
            "11:00:00",
            "completed",
            Some("success"),
        ),
        a_run(
            103,
            "ci",
            "workflow_dispatch",
            "11:00:00",
            "completed",
            Some("success"),
        ),
    ] {
        let runs = [later, ci(101, "10:00:00", "failure")].concat();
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

/// A run that no pull request started never answers for the head, whatever its event and whichever started last.
///
/// Scenario: the machine on which the pull request merges, whose head holds
/// four completed runs of `ci.yml`, each with a `ci-ok` that passed, and no
/// run that a pull request started: one of a push, one of the schedule, one
/// started by hand, and one whose event, `merge_group`, the tool does not
/// know. What varies is which of the four started last.
///
/// Expected behavior:
/// - each exits 1 with one finding at the workflow that says `ci-ok` has not
///   run on the head, with the command that watches the pull request's
///   checks;
/// - no run's jobs are read;
/// - none is merged.
#[test]
fn a_run_that_no_pull_request_started_never_answers_whatever_its_event() {
    let events = ["push", "schedule", "workflow_dispatch", "merge_group"];
    for last in events {
        let mut fake = landable();
        let mut runs = String::new();
        for (id, event) in (201_u64..).zip(events) {
            let started = if event == last {
                "13:00:00"
            } else {
                "12:00:00"
            };
            runs.push_str(&a_run(
                id,
                "ci",
                event,
                started,
                "completed",
                Some("success"),
            ));
            fake = fake.answering(&format!("actions/runs/{id}/jobs"), exits(0, JOBS_GREEN));
        }
        let fake = fake.answering(key::RUNS, exits(0, &runs));

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings, "{last}");
        assert_eq!(
            run.out,
            [refusal(
                PLACE,
                &format!("`ci-ok` has not run on the head `{HEAD}` of the pull request #12."),
                "Wait for the pull request's run to start: `gh pr checks 12 --watch`."
            )]
        );
        assert!(!fake.ran("/jobs?filter=latest"), "{last}");
        assert!(!fake.ran(key::MERGE), "{last}");
    }
}
