// SPDX-License-Identifier: Apache-2.0
//! Check 5: `ci-ok` passed on the head, in a pull request's run on that
//! commit, the one that started last.
//!
//! The check goes by the commit's runs, never by its check runs. While a run
//! is going it has no job `ci-ok` yet, and the commit no such check run from
//! it: `ci-ok` waits for every other job. So the check runs of a commit
//! whose first run was green, and whose second is going, hold a green
//! `ci-ok` alone, and would read as passed.
//!
//! Of the runs at the head, only those of the workflow `ci` that a pull
//! request started count ([`deciding`]): a `ci-ok` of another workflow is no
//! answer, and neither is a run by hand or of the schedule on the same
//! commit, which judges no change. The one that started last decides, by the
//! start of its latest attempt, which a run started again moves; its id and
//! the time it was made do not move, and the time it ended says nothing,
//! since a cancelled run ends at once.
//!
//! | The deciding run | `land` |
//! |---|---|
//! | none | refuses: `ci-ok` has not run on the head |
//! | not yet completed | refuses: `ci-ok` has not answered yet, and says where the run stands |
//! | completed, and its job `ci-ok` succeeded | passes |
//! | completed otherwise, and the run was cancelled | refuses: an edit of the title or the description, or a newer push, cancelled it, and it is run again |
//! | completed otherwise, and the run failed | refuses: `ci-ok` is red, and the run's failed steps say why |
//! | completed otherwise | refuses, and says how the run and its job `ci-ok` concluded |
//!
//! A cancelled run's `ci-ok` concludes `failure`, since that job always
//! runs, so only the run's own conclusion tells a cancelled run from a red
//! one. A job `ci-ok` that was skipped, that has no conclusion or that is
//! not among the run's jobs has not succeeded, whatever the run concluded.
//! Each of GitHub's kinds is matched whole ([`super::github::kinds`]): on a
//! status or a conclusion that the tool does not know, the check refuses.
//!
//! **Not told apart: two pull requests at one head commit,** as when one
//! branch is opened against two bases. The runs are asked for by commit, and
//! a run does not say which pull request started it: the pull requests that
//! GitHub lists on a run are those open at that head when it is asked, and
//! none once they close. So the run of either counts for both, though each
//! was judged against its own base.

use crate::ci::{CHECK, WORKFLOW};
use crate::finding::{Finding, ToolFailure};

use super::LINT;
use super::github::{Conclusion, Event, Github, Job, Pull, Run, Status};
use super::places::{self, Pages};

/// Returns the refusal of a head on which `ci-ok` has not passed.
///
/// # Errors
///
/// Returns a failure of `gh` when the runs or the jobs cannot be read.
pub fn check(
    github: &Github<'_>,
    pull: &Pull,
    pages: &Pages<'_>,
) -> Result<Option<Finding>, ToolFailure> {
    let runs = github.runs(&pull.head)?;
    let Some(run) = deciding(&runs) else {
        return Ok(Some(refused(
            pages,
            pull,
            "has not run on",
            "",
            &format!(
                "Wait for the pull request's run to start: `gh pr checks {} --watch`.",
                pull.number
            ),
        )));
    };
    let id = run.id;
    let stands = format!(": the run {id} is `{}`", run.status.said());
    match &run.status {
        Status::Completed => Ok(judged(pull, run, &github.jobs(id)?, pages)),
        Status::InProgress
        | Status::Queued
        | Status::Requested
        | Status::Waiting
        | Status::Pending => Ok(Some(refused(
            pages,
            pull,
            "has not answered yet on",
            &stands,
            &format!("Wait for it: `gh run watch {id}`."),
        ))),
        Status::Unknown(_) => Ok(Some(refused(
            pages,
            pull,
            "has not answered yet on",
            &format!("{stands}, a status that `land` does not know"),
            &format!("Read where it stands with `gh run view {id}`."),
        ))),
    }
}

/// Returns the run that decides: of the runs of the workflow that a pull
/// request started, the one whose latest attempt started last, and of two
/// that started together the one made last.
#[must_use]
pub fn deciding(runs: &[Run]) -> Option<&Run> {
    runs.iter()
        .filter(|run| run.path == WORKFLOW && by_a_pull_request(&run.event))
        .max_by(|one, other| (&one.started, one.id).cmp(&(&other.started, other.id)))
}

/// Returns whether a pull request started a run that this event started.
fn by_a_pull_request(event: &Event) -> bool {
    match event {
        Event::PullRequest => true,
        Event::Push | Event::Schedule | Event::WorkflowDispatch | Event::Unknown(_) => false,
    }
}

/// Returns whether a run or a job that ended so succeeded.
fn succeeded(conclusion: Option<&Conclusion>) -> bool {
    match conclusion {
        Some(Conclusion::Success) => true,
        Some(
            Conclusion::Failure
            | Conclusion::Cancelled
            | Conclusion::Skipped
            | Conclusion::TimedOut
            | Conclusion::ActionRequired
            | Conclusion::Neutral
            | Conclusion::Stale
            | Conclusion::StartupFailure
            | Conclusion::Unknown(_),
        )
        | None => false,
    }
}

/// Returns how a run or a job ended, as a refusal says it.
fn concluded(conclusion: Option<&Conclusion>) -> String {
    conclusion.map_or_else(
        || "has no conclusion".to_owned(),
        |conclusion| format!("concluded `{}`", conclusion.said()),
    )
}

/// Returns the refusal of a completed run in which `ci-ok` did not succeed.
fn judged(pull: &Pull, run: &Run, jobs: &[Job], pages: &Pages<'_>) -> Option<Finding> {
    let check = jobs.iter().find(|job| job.name == CHECK);
    if succeeded(check.and_then(|job| job.conclusion.as_ref())) {
        return None;
    }
    let id = run.id;
    Some(match &run.conclusion {
        Some(Conclusion::Cancelled) => refused(
            pages,
            pull,
            "did not pass on",
            &format!(": its latest run, {id}, was cancelled"),
            &format!("Run it again, and wait for it: `gh run rerun {id}`."),
        ),
        Some(Conclusion::Failure) => refused(
            pages,
            pull,
            "is red on",
            &format!(", in the run {id}"),
            &format!(
                "Read its failed steps with `gh run view {id} --log-failed`, mend the change, and have what moved read before a record names the head."
            ),
        ),
        Some(
            Conclusion::Success
            | Conclusion::Skipped
            | Conclusion::TimedOut
            | Conclusion::ActionRequired
            | Conclusion::Neutral
            | Conclusion::Stale
            | Conclusion::StartupFailure
            | Conclusion::Unknown(_),
        )
        | None => refused(
            pages,
            pull,
            "did not pass on",
            &format!(
                ": its latest run, {id}, {}, and its job `{CHECK}` {}",
                concluded(run.conclusion.as_ref()),
                check.map_or_else(
                    || "is not among its jobs".to_owned(),
                    |job| concluded(job.conclusion.as_ref())
                )
            ),
            &format!(
                "Read what stopped it with `gh run view {id}`, and run it again once that is mended: `gh run rerun {id}`."
            ),
        ),
    })
}

/// Returns a refusal at the workflow: `ci-ok`, what it did on the head, and
/// where.
fn refused(pages: &Pages<'_>, pull: &Pull, did: &str, wherein: &str, the_move: &str) -> Finding {
    pages.finding(
        LINT,
        &places::THE_CHECK,
        &format!(
            "`{CHECK}` {did} the head `{}` of the pull request #{}{wherein}",
            pull.head, pull.number
        ),
        the_move,
    )
}
