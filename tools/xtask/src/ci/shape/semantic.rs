// SPDX-License-Identifier: Apache-2.0
//! The semantic tier's workflow, `.github/workflows/semantic.yml`, held where
//! it reaches perch's key and decides what perch is asked, so that the key
//! reaches no stranger's change and nothing but the tier's command:
//!
//! - it runs on `pull_request` alone, whose kinds of activity the shape's
//!   rule of `pull_request` holds, and on no other event;
//! - its `env:` is [`WORKFLOW_ENV`], and its one job is [`JOB`];
//! - the job runs on [`RUNNER`], on [`CONDITION`] alone, which skips a
//!   fork's pull request and Dependabot's, with `contents: read` and no
//!   other grant, and states no `env`, `defaults`, `container`, `services`
//!   or `strategy`;
//! - the steps of [`SEMANTIC`] stand whole, in their order: the pins read,
//!   perch installed from its lockfile, and the one step that reads the key
//!   and asks perch at [`ENDPOINT`], each its name, its script line for line
//!   and its `env:`;
//! - no other line of the job names perch or the tier's command.
//!
//! `ci-ok` does not read this workflow's run, so nothing here fails a pull
//! request. Where the key may be reached is the release's stage's rule
//! (`SECRETS` of `tools/xtask/src/release/guarded/minted.rs`).

use serde_json::{Map, Value};

use super::Found;
use super::required::{Held, JOB_KEYS, RUNNER, Table, WORKFLOW_ENV, env_is, steps};
use super::shell;

/// The workflow, from the root.
pub const WORKFLOW: &str = ".github/workflows/semantic.yml";

/// Its one job.
pub const JOB: &str = "semantic";

/// The job's condition: a pull request from this repository, by anyone but
/// Dependabot.
pub const CONDITION: &str = "${{ github.event.pull_request.head.repo.full_name == github.repository && github.event.pull_request.user.login != 'dependabot[bot]' }}";

/// The API's endpoint, which the step that asks perch names in
/// `PERCH_BASE_URL` beside the API key: without it perch signs in to its own
/// cloud and reads the key as that sign-in.
pub const ENDPOINT: &str = "https://api.typesafe.ai/v1/systemone";

/// The table, as its findings name it.
const TABLE: Table = Table {
    name: "SEMANTIC",
    home: "tools/xtask/src/ci/shape/semantic.rs",
};

/// The steps of the job held whole, in their order.
pub const SEMANTIC: [Held; 3] = [
    Held {
        name: "Read the pins",
        script: &["cargo xtask ci pins | tee -a \"$GITHUB_OUTPUT\""],
        env: &[],
    },
    Held {
        name: "Install perch from its lockfile",
        script: &["pnpm --dir .perch install --frozen-lockfile --ignore-scripts"],
        env: &[],
    },
    Held {
        name: "Ask the rules of the change's code",
        script: &[
            "cargo xtask semantic --base \"$BASE\" --format github | tee \"$RUNNER_TEMP/semantic\"",
        ],
        env: &[
            ("BASE", "${{ github.event.pull_request.base.sha }}"),
            ("PERCH_API_KEY", "${{ secrets.PERCH_API_KEY }}"),
            ("PERCH_BASE_URL", ENDPOINT),
        ],
    },
];

/// The rule over the semantic tier's workflow.
pub(super) fn held(found: &mut Found<'_>, document: &Value) {
    let events = document.get("on").and_then(Value::as_object);
    let alone = events.is_some_and(|events| {
        events.keys().eq(["pull_request"])
            && events
                .get("pull_request")
                .and_then(Value::as_object)
                .is_some_and(|filters| filters.keys().eq(["types"]))
    });
    if !alone {
        found.at(
            "on:",
            "The semantic tier's workflow runs on another event than `pull_request` with its `types`, so its key could reach another change than a maintainer's pull request",
            "Give it `on:`, `pull_request:`, `types: [opened, synchronize, reopened, edited]`, and nothing else.",
        );
    }
    if !env_is(document.get("env"), &WORKFLOW_ENV) {
        found.at(
            "env:",
            "The semantic tier's workflow gives every step an `env:` other than the one the shape states, so perch may read other values",
            "Give the workflow exactly the `env:` of `WORKFLOW_ENV` in `tools/xtask/src/ci/shape/required/stated.rs`.",
        );
    }
    let jobs = document.get("jobs").and_then(Value::as_object);
    let Some(job) = jobs.and_then(|jobs| jobs.get(JOB)) else {
        found.at(
            "jobs:",
            &format!("The semantic tier's workflow holds no job `{JOB}`"),
            &format!("Keep the one job `{JOB}`, with the steps `SEMANTIC` states."),
        );
        return;
    };
    for other in jobs.into_iter().flat_map(Map::keys).filter(|id| *id != JOB) {
        found.at(
            &format!("  {other}:"),
            &format!("The semantic tier's workflow holds the job `{other}` beside `{JOB}`, which the shape does not hold"),
            &format!("Take the job `{other}` out; the tier's work is the job `{JOB}`'s."),
        );
    }
    settings(found, job);
    let counted = steps(found, TABLE, (JOB, job), &SEMANTIC);
    named(found, job, &counted);
}

/// The job's runner, condition, grants, and the keys that change how its
/// steps run.
fn settings(found: &mut Found<'_>, job: &Value) {
    let near = format!("  {JOB}:");
    if job.get("runs-on").and_then(Value::as_str) != Some(RUNNER) {
        found.at(
            &near,
            &format!(
                "The job `{JOB}` does not run on `{RUNNER}`, so perch may run among other tools"
            ),
            &format!("Give the job `runs-on: {RUNNER}`."),
        );
    }
    if job.get("if").and_then(Value::as_str).map(str::trim) != Some(CONDITION) {
        found.at(
            &near,
            &format!("The job `{JOB}` runs on another condition than the one that skips a fork's pull request and Dependabot's, so its key could reach a run that should hold none"),
            &format!("Give the job `{JOB}` the condition `if: {CONDITION}`."),
        );
    }
    let read_only = job
        .get("permissions")
        .and_then(Value::as_object)
        .is_some_and(|grants| {
            grants.len() == 1 && grants.get("contents").and_then(Value::as_str) == Some("read")
        });
    if !read_only {
        found.at(
            &near,
            &format!("The job `{JOB}` is granted more than `contents: read`, and it reports by annotations, which need no grant"),
            &format!("Give the job `{JOB}` `permissions:`, `contents: read`, and nothing else."),
        );
    }
    for key in JOB_KEYS.iter().filter(|key| job.get(**key).is_some()) {
        found.at(
            &near,
            &format!("The job `{JOB}` states `{key}`, which changes how perch runs"),
            &format!("Take `{key}` out of the job `{JOB}`."),
        );
    }
}

/// The lines of the job's other steps that name perch or the tier's
/// command, each a finding at its step.
fn named(found: &mut Found<'_>, job: &Value, counted: &std::collections::BTreeSet<usize>) {
    let steps = job
        .get("steps")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    for (at, step) in steps
        .iter()
        .enumerate()
        .filter(|(at, _)| !counted.contains(at))
    {
        let script = step.get("run").and_then(Value::as_str).unwrap_or_default();
        for line in shell::code(script) {
            let words = shell::words(line);
            if words
                .iter()
                .any(|word| word.contains("perch") || word == "semantic")
            {
                let text = line.trim();
                found.at_step(
                    JOB,
                    at,
                    text,
                    &format!("A line of the job `{JOB}` names perch or the tier's command and is not in a step that `SEMANTIC` holds: `{text}`"),
                    "Run perch only in its held step; take this line out.",
                );
            }
        }
    }
}
