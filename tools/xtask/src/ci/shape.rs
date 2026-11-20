// SPDX-License-Identifier: Apache-2.0
//! The shape that every workflow and every action of the repository holds,
//! judged on each file's parsed document, read by `serde-saphyr` with its
//! booleans strict, so that `on` stays a key, and a key given twice is refused.
//! On a pull request GitHub runs the pull request's own workflow, so a change
//! could weaken the gate and pass it; this check, the code owners' review of
//! `.github/` and zizmor stand against that.
//!
//! | Rule | Why |
//! |---|---|
//! | the workflow states `permissions: {}` at its top, and each job its own `permissions` | a job holds the least it needs |
//! | each job states `timeout-minutes` | a job that hangs ends |
//! | no `pull_request_target`; no `paths` or `paths-ignore` under any event; under `pull_request`, no `branches` or `branches-ignore`, and `types` exactly `[opened, synchronize, reopened, edited]` | no job runs a stranger's code with a secret, and the required check reports on every push of every pull request, and again when its base changes |
//! | no `continue-on-error`, at any level | a failure is never read as a pass |
//! | every `uses` is the repository's own action in the self-repository form (`$/…`), or a full commit hash | an action cannot change under the workflow, nor be swapped on disk by an earlier step |
//! | every checkout states `persist-credentials: false` | no later step finds the token on disk |
//! | no `${{ … }}` inside a `run` script | a value reaches a script only through `env`, never as code |
//! | every `shell`, at any level, is `bash --noprofile --norc -euo pipefail {0}`, and a workflow states it as its default | a failing command, an unset variable or a broken pipe stops a script |
//! | a job with a `strategy` states `fail-fast: false` | a cancelled leg never hides a real red |
//! | no job states a `name`, and exactly one job across the workflows has the id `ci-ok` | the required check is reported by the one job that judges |
//! | `ci-ok` runs `if: always()`, needs every other job, and no step of it runs on any other condition | the required check answers whatever happened, and judges every time |
//! | a job that fetches the run's artefacts fetches by `artifact-ids`, never by a name; runs nothing it fetched before a step checks it with `sha256sum --check`; and gives no token to the step that runs it | nothing that code in `verify` writes into the run's artefacts can stand in for the tool that judges, or hold a token |
//!
//! A limit: a shape cannot read what a script does. `cargo xtask verify ||
//! true` in a step holds every rule above and never fails; the code owners'
//! review of `.github/` is what stands against it.

use serde_json::{Map, Value};

use crate::finding::Finding;

use super::REQUIRED;

/// The id of every finding of the shape.
pub const LINT: &str = "ci";

/// The one shell that every script runs under.
pub const SHELL: &str = "bash --noprofile --norc -euo pipefail {0}";

/// The keys that filter the events of a pull request, which would keep the
/// required check from reporting.
const FILTERS: [&str; 4] = ["branches", "branches-ignore", "paths", "paths-ignore"];

/// The kinds of a pull request's activity that start a run: the defaults,
/// and `edited`, which a change of base fires.
const TYPES: [&str; 4] = ["opened", "synchronize", "reopened", "edited"];

/// The download of the run's artefacts.
const DOWNLOAD: &str = "actions/download-artifact@";

/// What a script that checks a fetched file runs.
const CHECK: &str = "sha256sum --check";

/// Names what holds a step: a workflow's job, whose default is the one
/// shell, or an action, where each script states its shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holder {
    /// A job of a workflow.
    Workflow,
    /// A composite action.
    Action,
}

/// The findings of one file, each at the line its words are on.
struct Found<'f> {
    path: &'f str,
    text: &'f str,
    findings: Vec<Finding>,
}

impl Found<'_> {
    /// A finding at the first line that holds `near`, else at line 1.
    fn at(&mut self, near: &str, what: &str, fix: &str) {
        let line = self
            .text
            .lines()
            .position(|line| !near.is_empty() && line.contains(near))
            .and_then(|index| u32::try_from(index + 1).ok())
            .unwrap_or(1);
        self.findings
            .push(Finding::new(LINT, self.path, line, what, fix));
    }
}

/// Reads a workflow or an action as YAML.
///
/// # Errors
///
/// Returns the parser's reason when the text is not one YAML document.
pub fn parse(text: &str) -> Result<Value, String> {
    serde_saphyr::from_str_with_options::<Value>(
        text,
        serde_saphyr::options! { strict_booleans: true },
    )
    .map_err(|error| error.to_string())
}

/// Returns a finding for each rule that the workflow or action at `path`,
/// whose text is `text`, breaks. An action (`action.yml`) is held to the
/// rules of its steps.
#[must_use]
pub fn findings(path: &str, text: &str) -> Vec<Finding> {
    let mut found = Found {
        path,
        text,
        findings: Vec::new(),
    };
    match parse(text) {
        Err(why) => found.at(
            "",
            &format!("The file is not one YAML document that `ci shape` can read: {why}"),
            "Write it as one YAML document, each key once.",
        ),
        Ok(document) => {
            everywhere(&mut found, &document);
            if path.ends_with("action.yml") {
                let steps = document.pointer("/runs/steps").and_then(Value::as_array);
                for step in steps.into_iter().flatten() {
                    self::step(&mut found, step, Holder::Action);
                }
            } else {
                top(&mut found, &document);
                jobs(&mut found, &document);
            }
        }
    }
    found.findings
}

/// Returns a finding unless exactly one job across `workflows`, each a path
/// and its text, has the id `ci-ok`.
#[must_use]
pub fn across(workflows: &[(String, String)]) -> Vec<Finding> {
    let holders: Vec<&str> = workflows
        .iter()
        .filter(|(_, text)| {
            parse(text)
                .is_ok_and(|document| document.pointer(&format!("/jobs/{REQUIRED}")).is_some())
        })
        .map(|(path, _)| path.as_str())
        .collect();
    if holders.len() == 1 {
        return Vec::new();
    }
    let path = holders.get(1).copied().unwrap_or(super::WORKFLOW);
    vec![Finding::new(
        LINT,
        path,
        1,
        &format!(
            "{} job(s) across the workflows have the id `{REQUIRED}`, and the required check must be reported by exactly one",
            holders.len()
        ),
        &format!("Keep the one job `{REQUIRED}` of `{}`.", super::WORKFLOW),
    )]
}

/// The rules that hold at any depth: no `continue-on-error`, and every
/// `shell` the one shell.
fn everywhere(found: &mut Found<'_>, value: &Value) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                if key == "continue-on-error" {
                    found.at(
                        "continue-on-error",
                        "`continue-on-error` lets a failed step or job read as passed",
                        "Remove it; a job that may fail is not one the run is due.",
                    );
                }
                if key == "shell" && inner.as_str() != Some(SHELL) {
                    let shown = inner.as_str().unwrap_or("not a word");
                    found.at(
                        &format!("shell: {shown}"),
                        &format!("A script runs under `{shown}`, not `{SHELL}`"),
                        &format!("Give it `shell: {SHELL}`, or no `shell` in a workflow, whose default it is."),
                    );
                }
                everywhere(found, inner);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| everywhere(found, item)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// The rules of the workflow as a whole: its permissions, its shell and its
/// triggers.
fn top(found: &mut Found<'_>, document: &Value) {
    if document.get("permissions") != Some(&Value::Object(Map::new())) {
        found.at(
            "permissions:",
            "The workflow does not state `permissions: {}` at its top",
            "Add `permissions: {}` at the top, and grant each job what it uses in its own `permissions`.",
        );
    }
    if document
        .pointer("/defaults/run/shell")
        .and_then(Value::as_str)
        != Some(SHELL)
    {
        found.at(
            "defaults:",
            &format!("The workflow's scripts do not run under `{SHELL}` by default"),
            &format!("State it once: `defaults:`, `run:`, `shell: {SHELL}`."),
        );
    }
    let events = document.get("on").cloned().unwrap_or(Value::Null);
    let named: Vec<(String, Value)> = match events {
        Value::String(event) => vec![(event, Value::Null)],
        Value::Array(list) => list
            .into_iter()
            .filter_map(|event| event.as_str().map(|event| (event.to_owned(), Value::Null)))
            .collect(),
        Value::Object(map) => map.into_iter().collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) => Vec::new(),
    };
    for (event, filters) in named {
        if event == "pull_request_target" {
            found.at(
                "pull_request_target",
                "The workflow runs on `pull_request_target`, which gives a stranger's change the repository's secrets",
                "Run on `pull_request`.",
            );
        }
        for key in FILTERS {
            let filtered = filters.get(key).is_some();
            let held = event == "pull_request" || key.starts_with("paths");
            if filtered && held {
                found.at(
                    &format!("{key}:"),
                    &format!("`{event}` is filtered by `{key}`, so on some changes the workflow does not run and its required check never reports"),
                    "Remove the filter; `cargo xtask ci plan` decides inside the run what a change is due.",
                );
            }
        }
        if event == "pull_request" {
            activity(found, &filters);
        }
    }
}

/// The rule of `pull_request`'s `types`: exactly the four kinds that start a
/// run, `edited` among them.
fn activity(found: &mut Found<'_>, filters: &Value) {
    let mut named: Vec<&str> = filters
        .get("types")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |types| {
            types.iter().filter_map(Value::as_str).collect()
        });
    named.sort_unstable();
    let mut wanted = TYPES.to_vec();
    wanted.sort_unstable();
    if named != wanted {
        found.at(
            "pull_request:",
            &format!("`pull_request` does not state `types: [{}]`, so a run is not started on each push, or not again when the base changes", TYPES.join(", ")),
            &format!("Give `pull_request` exactly `types: [{}]`.", TYPES.join(", ")),
        );
    }
}

/// The rules of a job that fetches the run's artefacts: by id, checked before
/// it runs, and with no token where it runs.
fn fetched(found: &mut Found<'_>, id: &str, steps: &[Value]) {
    let downloads: Vec<&Value> = steps
        .iter()
        .filter(|step| {
            step.get("uses")
                .and_then(Value::as_str)
                .is_some_and(|uses| uses.starts_with(DOWNLOAD))
        })
        .collect();
    let mut folders = Vec::new();
    for download in &downloads {
        let by_id = download.pointer("/with/artifact-ids").is_some();
        let by_name =
            download.pointer("/with/name").is_some() || download.pointer("/with/pattern").is_some();
        if !by_id || by_name {
            found.at(DOWNLOAD, &format!("The job `{id}` fetches the run's artefacts by name, which code that the run executed could have written"), "Fetch by `artifact-ids`, the id that the job that made the artefact gives as an output.");
        }
        let folder = download
            .pointer("/with/path")
            .and_then(Value::as_str)
            .and_then(|path| path.rsplit('/').next())
            .unwrap_or_default()
            .to_owned();
        if !folder.is_empty() {
            folders.push(format!("/{folder}"));
        }
    }
    if downloads.is_empty() {
        return;
    }
    let scripts: Vec<(&str, &Value)> = steps
        .iter()
        .filter_map(|step| {
            step.get("run")
                .and_then(Value::as_str)
                .map(|run| (run, step))
        })
        .collect();
    let checked = scripts.iter().position(|(run, _)| run.contains(CHECK));
    for (index, (run, step)) in scripts.iter().enumerate() {
        let touches = folders.iter().any(|folder| run.contains(folder.as_str()))
            || run.contains(super::JUDGE);
        if !touches || run.contains(CHECK) {
            if touches && tokened(step) {
                found.at(run.lines().next().unwrap_or_default().trim(), &format!("A step of `{id}` that holds what it fetched also holds a token"), "Read the API in a step of its own, and run the fetched tool in a step with no token.");
            }
            continue;
        }
        if checked.is_none_or(|checked| checked > index) {
            found.at(run.lines().next().unwrap_or_default().trim(), &format!("The job `{id}` runs what it fetched before a step checks it with `{CHECK}`"), "Check the fetched file against the SHA-256 that the job that made it gives, before anything runs it.");
        }
        if tokened(step) {
            found.at(run.lines().next().unwrap_or_default().trim(), &format!("A step of `{id}` runs what it fetched with a token in its environment"), "Read the API in a step of its own, and run the fetched tool in a step with no token.");
        }
    }
}

/// Returns whether a step's environment holds a token.
fn tokened(step: &Value) -> bool {
    step.get("env")
        .and_then(Value::as_object)
        .is_some_and(|env| {
            env.iter().any(|(name, value)| {
                let text = value.as_str().unwrap_or_default();
                name.contains("TOKEN") || text.contains("github.token") || text.contains("secrets.")
            })
        })
}

/// The rules of each job, and of `ci-ok` among them.
fn jobs(found: &mut Found<'_>, document: &Value) {
    let Some(jobs) = document.get("jobs").and_then(Value::as_object) else {
        found.at("jobs:", "The workflow holds no jobs", "Give it `jobs:`.");
        return;
    };
    for (id, job) in jobs {
        let near = format!("  {id}:");
        if job.get("name").is_some() {
            found.at(
                &near,
                &format!("The job `{id}` states a `name`, which GitHub reports in place of its id"),
                "Remove the `name`; a job is reported by its id.",
            );
        }
        if job.get("timeout-minutes").is_none() {
            found.at(
                &near,
                &format!("The job `{id}` states no `timeout-minutes`"),
                "Give it `timeout-minutes`, with a comment on what the number covers.",
            );
        }
        if job.get("permissions").is_none() {
            found.at(
                &near,
                &format!("The job `{id}` states no `permissions`"),
                "Give it `permissions`, the least it uses: `contents: read` to read the tree.",
            );
        }
        if job.get("strategy").is_some()
            && job.pointer("/strategy/fail-fast") != Some(&Value::Bool(false))
        {
            found.at(
                &near,
                &format!("The job `{id}` has a `strategy` without `fail-fast: false`"),
                "Add `fail-fast: false`, so that a cancelled leg never hides a real red.",
            );
        }
        let steps = job.get("steps").and_then(Value::as_array);
        for step in steps.into_iter().flatten() {
            self::step(found, step, Holder::Workflow);
        }
        fetched(found, id, steps.map_or(&[], Vec::as_slice));
        if id == REQUIRED {
            required(found, job, jobs);
        }
    }
}

/// The rules of `ci-ok`, given every job of its workflow.
fn required(found: &mut Found<'_>, job: &Value, jobs: &Map<String, Value>) {
    let near = format!("  {REQUIRED}:");
    if !job.get("if").and_then(Value::as_str).is_some_and(always) {
        found.at(&near, &format!("The job `{REQUIRED}` does not run `if: always()`, so a failure before it skips it, and a skipped required check reads as passed"), "Give it `if: ${{ always() }}`.");
    }
    let needs: Vec<&str> = match job.get("needs") {
        Some(Value::String(one)) => vec![one.as_str()],
        Some(Value::Array(many)) => many.iter().filter_map(Value::as_str).collect(),
        Some(_) | None => Vec::new(),
    };
    for other in jobs.keys().filter(|other| *other != REQUIRED) {
        if !needs.contains(&other.as_str()) {
            found.at(&near, &format!("The job `{REQUIRED}` does not need `{other}`, so it can answer before `{other}` ends"), &format!("Add `{other}` to its `needs`."));
        }
    }
    let steps = job.get("steps").and_then(Value::as_array);
    for step in steps.into_iter().flatten() {
        if let Some(condition) = step
            .get("if")
            .and_then(Value::as_str)
            .filter(|condition| !always(condition))
        {
            found.at(&format!("if: {condition}"), &format!("A step of `{REQUIRED}` runs only `if: {condition}`, so the run can end without its verdict"), &format!("Let every step of `{REQUIRED}` run, or run it on `always()` alone."));
        }
    }
}

/// Returns whether a condition is `always()`, in either spelling.
fn always(condition: &str) -> bool {
    matches!(condition.trim(), "${{ always() }}" | "always()")
}

/// The rules of one step: its `uses`, a checkout's credentials, its script's
/// expressions, and, in an action, its shell.
fn step(found: &mut Found<'_>, step: &Value, holder: Holder) {
    if let Some(uses) = step.get("uses").and_then(Value::as_str) {
        if !pinned(uses) {
            found.at(uses, &format!("`{uses}` is not pinned by a full commit hash"), "Pin it by its 40-character commit, with its version in a comment, `owner/action@<commit> # vX.Y.Z`; name the repository's own action as `$/<path>`.");
        }
        let kept = step.pointer("/with/persist-credentials");
        let dropped =
            kept == Some(&Value::Bool(false)) || kept.and_then(Value::as_str) == Some("false");
        if uses.starts_with("actions/checkout@") && !dropped {
            found.at(
                uses,
                "The checkout keeps its credentials on disk",
                "Add `persist-credentials: false` under its `with:`.",
            );
        }
    }
    if let Some(script) = step.get("run").and_then(Value::as_str) {
        if let Some(line) = script.lines().find(|line| line.contains("${{")) {
            found.at(line.trim(), "An expression is written inside a `run` script", "Pass the value through the step's `env:`, and read it in the script as `\"$NAME\"`.");
        }
        if holder == Holder::Action && step.get("shell").is_none() {
            let first = script.lines().next().unwrap_or_default().trim();
            found.at(
                first,
                &format!("A script of the action does not run under `{SHELL}`"),
                &format!("Give each step with `run:` the line `shell: {SHELL}`."),
            );
        }
    }
}

/// Returns whether a `uses:` value is the repository's own action in the
/// self-repository form, or names a commit by its full hash.
fn pinned(value: &str) -> bool {
    let value = value.split_whitespace().next().unwrap_or_default();
    value.starts_with("$/")
        || value.rsplit_once('@').is_some_and(|(_, commit)| {
            commit.len() == 40
                && commit
                    .chars()
                    .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        })
}

#[cfg(test)]
mod tests {
    use super::{always, parse, pinned};

    #[test]
    fn a_use_is_pinned_by_its_full_commit_or_is_the_repository_s_own() {
        assert!(pinned(
            "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1"
        ));
        assert!(pinned("$/.github/actions/release-tool"));
        assert!(!pinned("./.github/actions/release-tool"));
        assert!(!pinned("actions/checkout@v7"));
        assert!(!pinned("actions/checkout@3d3c42e5"));
        assert!(!pinned(
            "actions/checkout@3D3C42E5AAC5BA805825DA76410C181273BA90B1"
        ));
    }

    #[test]
    fn on_stays_a_key_and_a_key_given_twice_is_refused() {
        let document = parse("on:\n  push:\nyes: no\n");
        assert!(
            document
                .as_ref()
                .is_ok_and(|document| document.get("on").is_some()
                    && document.get("yes").and_then(|value| value.as_str()) == Some("no")),
            "{document:?}"
        );
        assert!(parse("jobs: 1\njobs: 2\n").is_err());
        assert!(always("${{ always() }}") && always("always()") && !always("${{ false }}"));
    }
}
