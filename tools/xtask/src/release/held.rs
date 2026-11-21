// SPDX-License-Identifier: Apache-2.0
//! What the release holds exactly, recorded in this folder (`held.yml`, JSON
//! under an SPDX line, which the workflows' YAML parser reads) so
//! that a change to it is a change to a held file: the workflow's own keys
//! (its triggers, permissions, environment and defaults), every job that
//! holds a credential (a permission to write, the identity token, the
//! environment `release`, or a token or secret in any of its strings), each
//! as the YAML parser reads it, and each lock of `packaging/` with every
//! package's version and hashes. The stage builds the same view from the
//! tree and finds each part that differs; it writes the tree's view under
//! the target directory, to be copied over the record when the change is
//! meant.

use serde_json::{Map, Value, json};

use crate::context::Context;
use crate::finding::{Finding, Outcome};
use crate::release::{LINT, WORKFLOW, parsed, unwritten};
use crate::system::System;

/// The record, as committed.
const RECORD: &str = include_str!("held.yml");

/// The record's first lines, above the view.
pub const HEADER: &str = concat!(
    "# SPDX-",
    "License-Identifier: Apache-2.0\n",
    "# What the stage `release` holds exactly; see `held.rs`. Written by the stage\n",
    "# under the target directory, and copied here when a change is meant.\n",
);

/// The record's path, from the root.
const RECORD_PATH: &str = "tools/xtask/src/release/held.yml";

/// The locks of `packaging/` that the record holds.
pub const LOCKS: [&str; 2] = ["packaging/wheel/build.txt", "packaging/musl/uv.txt"];

/// Whether a job holds a credential: a permission to write, the identity
/// token, the environment, or a token or a secret named in it.
fn credentialed(job: &Value) -> bool {
    parsed::permissions(job)
        .values()
        .any(|grant| grant.as_str() == Some("write"))
        || job.get("environment").is_some()
        || parsed::strings(job)
            .iter()
            .any(|text| text.contains("github.token") || text.contains("secrets."))
}

/// A lock's packages: each name with its version and hashes, in order.
#[must_use]
pub fn lock_view(text: &str) -> Value {
    let mut packages = Map::new();
    let mut current: Option<String> = None;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let entry = line.trim_end_matches('\\').trim();
        if let Some(hash) = entry.strip_prefix("--hash=") {
            let hashes = current
                .as_ref()
                .and_then(|name| packages.get_mut(name))
                .and_then(|package| package.get_mut("hashes"))
                .and_then(Value::as_array_mut);
            if let Some(hashes) = hashes {
                hashes.push(Value::String(hash.to_owned()));
            }
            continue;
        }
        let requirement = entry.split(" ;").next().unwrap_or(entry);
        let (name, version) = requirement.split_once("==").unwrap_or((requirement, ""));
        packages.insert(
            name.to_owned(),
            json!({"version": version, "hashes": [], "line": entry}),
        );
        current = Some(name.to_owned());
    }
    Value::Object(packages)
}

/// Returns `value` with each map's keys sorted, at every level, and each
/// list in its own order.
fn sorted(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map
                .into_iter()
                .map(|(key, inner)| (key, sorted(inner)))
                .collect();
            entries.sort_by(|left, right| left.0.cmp(&right.0));
            Value::Object(entries.into_iter().collect())
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sorted).collect()),
        other @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_)) => other,
    }
}

/// The record's text for `view`: the header, then the view as indented JSON.
#[must_use]
pub fn text(view: &Value) -> String {
    format!(
        "{HEADER}{}\n",
        serde_json::to_string_pretty(view).unwrap_or_default()
    )
}

/// The view of what the release holds, from the workflow's text and the
/// locks' texts, each map's keys sorted.
///
/// # Errors
///
/// Returns the parser's reason when the workflow is not one YAML document.
pub fn view(workflow: &str, locks: &[(&str, String)]) -> Result<Value, String> {
    let document = parsed::document(workflow)?;
    let mut top = document.as_object().cloned().unwrap_or_default();
    top.remove("jobs");
    let jobs: Map<String, Value> = parsed::jobs(&document)
        .into_iter()
        .filter(|(_, job)| credentialed(job))
        .map(|(id, job)| (id.to_owned(), job.clone()))
        .collect();
    let locks: Map<String, Value> = locks
        .iter()
        .map(|(path, text)| ((*path).to_owned(), lock_view(text)))
        .collect();
    let images: Map<String, Value> = parsed::jobs(&document)
        .into_iter()
        .flat_map(|(_, job)| parsed::steps(job).iter())
        .filter_map(|step| {
            let image = step.pointer("/env/IMAGE")?.as_str()?;
            let digest = step.pointer("/env/IMAGE_DIGEST")?.clone();
            Some((image.to_owned(), digest))
        })
        .collect();
    // Sorted at every level, since the record is a file that people copy
    // and read: GitHub runs a workflow whatever order its keys are written
    // in, so a reorder that changes nothing it runs changes no byte of the
    // record.
    Ok(sorted(
        json!({"workflow": top, "jobs": jobs, "locks": locks, "images": images}),
    ))
}

/// The parts of `view` that differ from `record`, each as its section and
/// name: `workflow`, `jobs.<id>`, `locks.<path>`.
#[must_use]
pub fn differences(view: &Value, record: &Value) -> Vec<String> {
    let mut found = Vec::new();
    if view.get("workflow") != record.get("workflow") {
        found.push("workflow".to_owned());
    }
    for section in ["jobs", "locks", "images"] {
        let names = |value: &Value| -> Vec<String> {
            value
                .get(section)
                .and_then(Value::as_object)
                .map_or_default(|map| map.keys().cloned().collect())
        };
        let mut all = names(view);
        all.extend(names(record));
        all.sort();
        all.dedup();
        for name in all {
            if view.pointer(&format!("/{section}/{}", pointer(&name)))
                != record.pointer(&format!("/{section}/{}", pointer(&name)))
            {
                found.push(format!("{section}.{name}"));
            }
        }
    }
    found
}

/// A key as a JSON pointer's part.
fn pointer(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// The findings of the tree against the record; the tree's view is written
/// under the target directory.
#[must_use]
pub fn held(context: &Context, system: &dyn System) -> Outcome {
    let workflow = system
        .read(&context.root.join(WORKFLOW))
        .unwrap_or_default();
    if workflow.trim().is_empty() {
        return Outcome::default();
    }
    let locks: Vec<(&str, String)> = LOCKS
        .iter()
        .map(|path| {
            (
                *path,
                system.read(&context.root.join(path)).unwrap_or_default(),
            )
        })
        .collect();
    let Ok(view) = view(&workflow, &locks) else {
        // The shape's rules find a workflow that cannot be parsed.
        return Outcome::default();
    };
    let record = parsed::document(RECORD).unwrap_or(Value::Null);
    let changed = differences(&view, &record);
    if changed.is_empty() {
        return Outcome::default();
    }
    let written = context.scratch(LINT.id()).join("held.yml");
    if let Err(why) = system.write(&written, &text(&view)) {
        return unwritten(&why);
    }
    let shown = written.display();
    Outcome::found(
        changed
            .iter()
            .map(|part| {
                let (file, line) = part.strip_prefix("locks.").map_or_else(
                    || (WORKFLOW, part.strip_prefix("jobs.").map_or(1, |id| parsed::line_of_job(&workflow, id))),
                    |lock| (lock, 1),
                );
                Finding::new(
                    LINT,
                    file,
                    line,
                    &format!("`{part}` differs from what `{RECORD_PATH}` holds of it, which a change to a job that holds a credential, the workflow's own keys or a lock must change with it"),
                    &format!("Undo the change; or, if it is meant, copy `{shown}` over `{RECORD_PATH}`, so that the change is reviewed as a change to a held file."),
                )
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::{LOCKS, RECORD, differences, lock_view, text, view};

    const WORKFLOW: &str = "on:\n  workflow_dispatch:\npermissions: {}\njobs:\n  build:\n    permissions:\n      contents: read\n    steps:\n      - run: make\n  publish:\n    environment: release\n    permissions:\n      id-token: write\n    steps:\n      - run: upload\n";
    const LOCK: &str = "# a lock\nhatchling==1.33.0 \\\n    --hash=sha256:aa \\\n    --hash=sha256:bb\n    # via x\n";

    /// The record's view holds the jobs that hold a credential, the workflow's
    /// own keys, and each lock's hashes.
    ///
    /// Scenario: a workflow started by hand with two jobs, `build`, which reads
    /// the repository, and `publish`, in the environment `release` with
    /// `id-token: write`; and a lock of one package, `hatchling`, with two
    /// hashes. Then copies: `publish` running another command; `build` running
    /// another command; a `push` trigger added; one of the lock's hashes taken
    /// out; and the workflow's token read in `build`'s step; and an empty lock.
    ///
    /// Expected behavior:
    /// - the view holds `publish` and not `build`;
    /// - it holds the trigger `workflow_dispatch`;
    /// - it holds `hatchling` with its two hashes;
    /// - the view against itself differs nowhere;
    /// - `publish` changed differs in `jobs.publish` alone;
    /// - `build` changed differs nowhere;
    /// - the trigger added differs in `workflow` alone;
    /// - the hash taken out differs in `locks.lock.txt` alone;
    /// - the token in `build` differs in `jobs.build` alone;
    /// - an empty lock's view holds no package.
    #[test]
    fn the_view_holds_the_credentialed_jobs_the_workflow_s_keys_and_each_hash() {
        let held = view(WORKFLOW, &[("lock.txt", LOCK.to_owned())]).unwrap_or_default();

        assert!(held.pointer("/jobs/publish").is_some());
        assert!(held.pointer("/jobs/build").is_none());
        assert!(held.pointer("/workflow/on/workflow_dispatch").is_some());
        assert_eq!(
            held.pointer("/locks/lock.txt/hatchling/hashes"),
            Some(&serde_json::json!(["sha256:aa", "sha256:bb"]))
        );
        assert_eq!(differences(&held, &held), Vec::<String>::new());
        let changed = |workflow: &str, lock: &str| {
            differences(
                &view(workflow, &[("lock.txt", lock.to_owned())]).unwrap_or_default(),
                &held,
            )
        };
        assert_eq!(
            changed(
                &WORKFLOW.replace("run: upload", "run: upload --other"),
                LOCK
            ),
            ["jobs.publish"]
        );
        assert_eq!(
            changed(&WORKFLOW.replace("run: make", "run: make other"), LOCK),
            Vec::<String>::new()
        );
        assert_eq!(
            changed(
                &WORKFLOW.replace("  workflow_dispatch:\n", "  workflow_dispatch:\n  push:\n"),
                LOCK
            ),
            ["workflow"]
        );
        assert_eq!(
            changed(WORKFLOW, &LOCK.replace("    --hash=sha256:bb\n", "")),
            ["locks.lock.txt"]
        );
        let token = WORKFLOW.replace(
            "      - run: make\n",
            "      - run: make\n        env:\n          GH_TOKEN: ${{ github.token }}\n",
        );
        assert_eq!(changed(&token, LOCK), ["jobs.build"]);
        assert_eq!(lock_view("").as_object().map(serde_json::Map::len), Some(0));
    }

    /// The view sorts every map's keys, at every level, and keeps each list
    /// in its order.
    ///
    /// Scenario: a workflow that writes `permissions` before `on`, the job
    /// `publish` before `check`, `publish`'s `steps` before its `permissions`
    /// and `environment`, `id-token` before `contents`, and a step's `run`
    /// before its `name`, with two steps, `upload` then `attest`; and a lock
    /// that holds `zipp` before `hatchling`, whose hashes are `bb` then `aa`.
    ///
    /// Expected behavior:
    /// - the view, as JSON, holds every map's keys sorted, at each level, and
    ///   the steps and the hashes in the order written, the whole text equal.
    #[test]
    fn the_view_sorts_every_map_s_keys_and_keeps_each_list_s_order() {
        let workflow = "permissions: {}\non:\n  workflow_dispatch:\njobs:\n  publish:\n    steps:\n      - run: upload\n        name: Upload\n      - run: attest\n    permissions:\n      id-token: write\n      contents: read\n    environment: release\n  check:\n    environment: release\n    steps:\n      - run: check\n";
        let lock = "zipp==3.0 \\\n    --hash=sha256:zz\nhatchling==1.33.0 \\\n    --hash=sha256:bb \\\n    --hash=sha256:aa\n";

        let held = view(workflow, &[("lock.txt", lock.to_owned())]).unwrap_or_default();

        assert_eq!(
            held.to_string(),
            r#"{"images":{},"jobs":{"check":{"environment":"release","steps":[{"run":"check"}]},"publish":{"environment":"release","permissions":{"contents":"read","id-token":"write"},"steps":[{"name":"Upload","run":"upload"},{"run":"attest"}]}},"locks":{"lock.txt":{"hatchling":{"hashes":["sha256:bb","sha256:aa"],"line":"hatchling==1.33.0","version":"1.33.0"},"zipp":{"hashes":["sha256:zz"],"line":"zipp==3.0","version":"3.0"}}},"workflow":{"on":{"workflow_dispatch":null},"permissions":{}}}"#
        );
    }

    /// The view of the tree's release is the committed record, byte for
    /// byte.
    ///
    /// Scenario: the release's workflow and the two locks of `packaging/`
    /// that the record holds, as the tree holds them, read into the view
    /// that the stage writes when it finds a difference.
    ///
    /// Expected behavior:
    /// - the record's text written from that view is `held.yml` as
    ///   committed, every byte.
    #[test]
    fn the_view_of_the_tree_s_release_is_the_committed_record_byte_for_byte() {
        let locks = [
            (
                LOCKS[0],
                include_str!("../../../../packaging/wheel/build.txt").to_owned(),
            ),
            (
                LOCKS[1],
                include_str!("../../../../packaging/musl/uv.txt").to_owned(),
            ),
        ];

        let held = view(
            include_str!("../../../../.github/workflows/release.yml"),
            &locks,
        )
        .unwrap_or_default();

        assert_eq!(text(&held), RECORD);
    }
}
