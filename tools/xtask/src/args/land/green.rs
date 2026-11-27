// SPDX-License-Identifier: Apache-2.0
//! Check 5: `ci-ok` passed on the head, in the pull request's own run that
//! started last.
//!
//! The check goes by the commit's runs, never by its check runs. While a run
//! is going it has no job `ci-ok` yet, and the commit no such check run from
//! it: `ci-ok` waits for every other job. So the check runs of a commit
//! whose first run was green, and whose second is going, hold a green
//! `ci-ok` alone, and would read as passed.
//!
//! Of the runs at the head, only those of the workflow `ci` that the pull
//! request itself started count ([`deciding`]): a `ci-ok` of another
//! workflow is no answer, and neither is a run by hand or of the schedule
//! on the same commit, which judges no change. The one that started last
//! decides, by the start of its latest attempt, which a run started again
//! moves; its id and the time it was made do not move, and the time it
//! ended says nothing, since a cancelled run ends at once.
//!
//! | The deciding run | `land` |
//! |---|---|
//! | none | refuses: `ci-ok` has not run on the head |
//! | not yet completed | refuses: it is still running |
//! | completed, and its job `ci-ok` succeeded | passes |
//! | completed otherwise, and the run was cancelled | refuses: an edit of the description or a newer push cancelled it, and it is run again |
//! | completed otherwise | refuses: `ci-ok` is red |
//!
//! A cancelled run's `ci-ok` concludes `failure`, since that job always
//! runs, so only the run's own conclusion tells a cancelled run from a red
//! one.

use crate::ci::{CHECK, WORKFLOW};
use crate::finding::{Finding, ToolFailure};

use super::github::{Github, Job, Pull, Run};
use super::refusal;

/// The event of a run that a pull request started.
const PULL_REQUEST: &str = "pull_request";

/// Returns the refusal of a head on which `ci-ok` has not passed.
///
/// # Errors
///
/// Returns a failure of `gh` when the runs or the jobs cannot be read.
pub fn check(github: &Github<'_>, pull: &Pull) -> Result<Option<Finding>, ToolFailure> {
    let runs = github.runs(&pull.head)?;
    let Some(run) = deciding(&runs) else {
        return Ok(Some(refused(
            pull,
            "has not run on",
            "",
            &format!(
                "Wait for the pull request's run to start: `gh pr checks {} --watch`.",
                pull.number
            ),
        )));
    };
    if run.status != "completed" {
        return Ok(Some(refused(
            pull,
            "is still running on",
            &format!(", in the run {}", run.id),
            &format!("Wait for it: `gh run watch {}`.", run.id),
        )));
    }
    Ok(judged(pull, run, &github.jobs(run.id)?))
}

/// Returns the run that decides: of the runs of the workflow that a pull
/// request started, the one whose latest attempt started last, and of two
/// that started together the one made last.
#[must_use]
pub fn deciding(runs: &[Run]) -> Option<&Run> {
    runs.iter()
        .filter(|run| run.path == WORKFLOW && run.event == PULL_REQUEST)
        .max_by(|one, other| (&one.started, one.id).cmp(&(&other.started, other.id)))
}

/// Returns the refusal of a completed run in which `ci-ok` did not succeed.
fn judged(pull: &Pull, run: &Run, jobs: &[Job]) -> Option<Finding> {
    let passed = jobs
        .iter()
        .any(|job| job.name == CHECK && job.conclusion.as_deref() == Some("success"));
    if passed {
        return None;
    }
    let id = run.id;
    Some(if run.conclusion.as_deref() == Some("cancelled") {
        refused(
            pull,
            "did not pass on",
            &format!(": its latest run, {id}, was cancelled"),
            &format!("Run it again, and wait for it: `gh run rerun {id}`."),
        )
    } else {
        refused(
            pull,
            "is red on",
            &format!(", in the run {id}"),
            &format!(
                "Read its failed steps with `gh run view {id} --log-failed`, mend the change, and have what moved read before a record names the head."
            ),
        )
    })
}

/// Returns a refusal at the workflow: `ci-ok`, what it did on the head, and
/// where.
fn refused(pull: &Pull, did: &str, wherein: &str, the_move: &str) -> Finding {
    refusal(
        WORKFLOW,
        1,
        &format!(
            "`{CHECK}` {did} the head `{}` of the pull request #{}{wherein}",
            pull.head, pull.number
        ),
        the_move,
    )
}
