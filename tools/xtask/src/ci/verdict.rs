// SPDX-License-Identifier: Apache-2.0
//! The answer of the job `ci-ok`, the one job that the repository requires:
//! green only when every job that the run was due succeeded.
//!
//! It reads the run's own list of jobs, as GitHub's API gives it
//! (`GET /repos/{owner}/{repo}/actions/runs/{run}/attempts/{attempt}/jobs`),
//! and never trusts a job that did not run to mean one that passed:
//!
//! - a due job missing from the list never started, and is a finding;
//! - a due job that ended other than `success` is a finding, `skipped` and
//!   `cancelled` among them;
//! - a job that was not due and ran is a finding too when it did not end in
//!   `success`, since what ran and failed is never green;
//! - `ci-ok` itself is not judged: it is still running.
//!
//! Each finding is at the job's line in `.github/workflows/ci.yml`, when the
//! file is there to read, else at line 1.

use serde_json::Value;

use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure};

use super::{CHECK, WORKFLOW};

/// The id of every finding: the name of the job that answers.
pub const LINT: Staged = Staged::CiOk;

/// The one way a job succeeds, as GitHub's API spells it.
const SUCCESS: &str = "success";

/// Holds one job of the run, as the API lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    /// The job's name, which is its id in the workflow.
    pub name: String,
    /// How it ended: `success`, `failure`, `cancelled`, `skipped` and the
    /// rest; `None` while it has not ended.
    pub conclusion: Option<String>,
}

/// Reads the jobs of the API's answer: `{"jobs": [{"name", "conclusion"}…]}`.
///
/// # Errors
///
/// Returns why, as a sentence, when the text is not that answer.
pub fn jobs(text: &str) -> Result<Vec<Job>, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|error| format!("It is not JSON: {error}"))?;
    let listed = value
        .get("jobs")
        .and_then(Value::as_array)
        .ok_or("It holds no array `jobs`.")?;
    listed
        .iter()
        .map(|job| {
            let name = job
                .get("name")
                .and_then(Value::as_str)
                .ok_or("A job has no `name`.")?;
            Ok(Job {
                name: name.to_owned(),
                conclusion: job
                    .get("conclusion")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            })
        })
        .collect()
}

/// Returns a finding for each job of `listed` that keeps the run from green,
/// given the jobs it was `due` and the workflow's text, for the lines.
#[must_use]
pub fn verdict(due: &[String], listed: &[Job], workflow: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    for name in due {
        let ran: Vec<&Job> = listed.iter().filter(|job| &job.name == name).collect();
        if ran.is_empty() {
            found.push(finding(
                name,
                workflow,
                "was due, and it is not in the run's list of jobs: it never started",
            ));
        }
        for job in ran {
            if let Some(how) = unsuccessful(job) {
                found.push(finding(name, workflow, &format!("was due, and {how}")));
            }
        }
    }
    for job in listed
        .iter()
        .filter(|job| job.name != CHECK && !due.contains(&job.name))
    {
        if let Some(how) =
            unsuccessful(job).filter(|_| job.conclusion.as_deref() != Some("skipped"))
        {
            found.push(finding(
                &job.name,
                workflow,
                &format!("was not due, and it ran and {how}"),
            ));
        }
    }
    found
}

/// Judges the run: its list of jobs as the API printed it, against the jobs
/// it was due.
#[must_use]
pub fn judge(due: &[String], listed: &str, workflow: &str) -> Outcome {
    if due.is_empty() {
        return Outcome::failed(ToolFailure::new(
            "xtask",
            "`--due` names no job, and a run is due `plan` at least.",
            "Pass the jobs that `cargo xtask ci plan` printed, as the job `ci-ok` of the workflow does.",
        ));
    }
    match jobs(listed) {
        Ok(listed) => {
            let mut outcome = Outcome::found(verdict(due, &listed, workflow));
            outcome.settle();
            outcome
        }
        Err(why) => Outcome::failed(ToolFailure::new(
            "xtask",
            &format!("The run's list of jobs cannot be read. {why}"),
            "Write the answer of GitHub's API for the run's jobs to the file, unchanged.",
        )),
    }
}

/// Says how a job did not succeed, or `None` when it did.
fn unsuccessful(job: &Job) -> Option<String> {
    match job.conclusion.as_deref() {
        Some(SUCCESS) => None,
        Some("skipped") => {
            Some("it was skipped: a job that did not run is not a success".to_owned())
        }
        Some("cancelled") => Some("it was cancelled before it passed".to_owned()),
        Some("failure") => Some("it failed".to_owned()),
        Some(other) => Some(format!("it ended `{other}`, which is not `{SUCCESS}`")),
        None => Some("it has not ended".to_owned()),
    }
}

/// The finding for the job `name`, at its line in the workflow.
fn finding(name: &str, workflow: &str, what: &str) -> Finding {
    Finding::new(
        LINT,
        WORKFLOW,
        line(workflow, name),
        &format!("The job `{name}` {what}"),
        &format!(
            "Read the log of `{name}` in this run, mend what it reports, and run the workflow again; `{CHECK}` is green only when every job the run is due succeeds."
        ),
    )
}

/// The line of the workflow that opens the job `name` under `jobs:`, or 1.
fn line(workflow: &str, name: &str) -> u32 {
    let opening = format!("  {name}:");
    workflow
        .lines()
        .skip_while(|text| text.trim_end() != "jobs:")
        .position(|text| text.trim_end() == opening)
        .and_then(|index| {
            let jobs = workflow
                .lines()
                .position(|text| text.trim_end() == "jobs:")?;
            u32::try_from(jobs + index + 1).ok()
        })
        .unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::line;

    /// A job is found at the line that opens it under `jobs:`, and else at line
    /// 1.
    ///
    /// Scenario: a workflow whose key `plan` is opened once under `on:`, at
    /// line 3, and once under `jobs:`, at line 5, with the job `verify` at line
    /// 7 and no job `advisories`; and an empty workflow.
    ///
    /// Expected behavior:
    /// - `plan` is at line 5, not at its line under `on:`;
    /// - `verify` is at line 7;
    /// - `advisories` is at line 1;
    /// - in the empty workflow, `plan` is at line 1.
    #[test]
    fn a_job_is_found_at_its_line_under_jobs_and_else_at_line_one() {
        let workflow = "name: ci\non:\n  plan:\njobs:\n  plan:\n    runs-on: x\n  verify:\n";

        assert_eq!(line(workflow, "plan"), 5);
        assert_eq!(line(workflow, "verify"), 7);
        assert_eq!(line(workflow, "advisories"), 1);
        assert_eq!(line("", "plan"), 1);
    }
}
