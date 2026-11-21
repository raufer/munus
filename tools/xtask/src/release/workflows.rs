// SPDX-License-Identifier: Apache-2.0
//! Nothing but the release's workflow publishes. The stage reads every
//! workflow under `.github/workflows/` and every action under
//! `.github/actions/`, through the one `System`, and holds what lets a job
//! publish, rather than the ways it might: a release or a `v*` tag needs a
//! grant to write, a registry's trusted publisher matches the environment
//! `release`, and anything else needs a stored secret. So no job is granted a
//! write but the release's four publishing jobs, and `attest` its identity
//! token and its attestations; no job outside those four is bound to
//! `release`; and no workflow or action names a secret but those of
//! [`SECRETS`], which is empty: a workflow that needs one names it there in
//! the same change.

use std::path::Path;

use serde_json::Value;

use crate::context::Context;
use crate::finding::Finding;
use crate::release::publishing::CHAIN;
use crate::release::{LINT, WORKFLOW, parsed};
use crate::system::System;

/// The secrets a workflow or an action may name; none.
pub const SECRETS: [&str; 0] = [];

/// The job of the release's workflow, beside the publishing ones, that may
/// write, and what it may write.
const ATTEST: (&str, [&str; 2]) = ("attest", ["id-token", "attestations"]);

/// The environment that a trusted publisher matches.
const ENVIRONMENT: &str = "release";

/// Every workflow and every action of the tree, each its path from the root
/// and its text.
#[must_use]
pub fn read(context: &Context, system: &dyn System) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for folder in [".github/workflows", ".github/actions"] {
        for path in crate::release::stated::under(system, &context.root.join(folder)) {
            let named = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            let workflow = folder.ends_with("workflows")
                && Path::new(named)
                    .extension()
                    .is_some_and(|extension| extension == "yml" || extension == "yaml");
            let action = named == "action.yml" || named == "action.yaml";
            if !(workflow || action) {
                continue;
            }
            if let Ok(text) = system.read(&path) {
                files.push((
                    crate::finding::relative(&path.display().to_string(), &context.root),
                    text,
                ));
            }
        }
    }
    files
}

/// The grants to write that `permissions` holds: each key granted `write`,
/// or the whole of `write-all`.
fn writes(permissions: Option<&Value>) -> Vec<String> {
    match permissions {
        Some(Value::String(all)) if all == "write-all" => vec!["write-all".to_owned()],
        Some(Value::Object(map)) => map
            .iter()
            .filter(|(_, grant)| grant.as_str() == Some("write"))
            .map(|(key, _)| key.clone())
            .collect(),
        _ => Vec::new(),
    }
}

/// Whether a job is bound to the environment `release`, by its name alone or
/// as `{name: release}`.
fn bound(job: &Value) -> bool {
    match job.get("environment") {
        Some(Value::String(name)) => name == ENVIRONMENT,
        Some(environment) => environment.get("name").and_then(Value::as_str) == Some(ENVIRONMENT),
        None => false,
    }
}

/// The secrets that `text` names, each once: the context `secrets`, and not
/// a word that ends in it, such as a step's id in `steps.secrets.outcome`.
fn secrets(text: &str) -> Vec<String> {
    let mut named: Vec<String> = text
        .match_indices("secrets.")
        .filter_map(|(at, word)| {
            let before = text.get(..at).and_then(|head| head.chars().next_back());
            if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
            {
                return None;
            }
            let rest = text.get(at + word.len()..)?;
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            (!name.is_empty()).then_some(name)
        })
        .collect();
    named.sort();
    named.dedup();
    named
}

/// The finding of each workflow or action of `files` that lets a job
/// publish outside the release's publishing jobs.
#[must_use]
pub fn publish_only_in_the_release(files: &[(String, String)]) -> Vec<Finding> {
    let mut found = Vec::new();
    for (path, text) in files {
        for name in secrets(text) {
            if !SECRETS.contains(&name.as_str()) {
                found.push(Finding::new(
                    LINT,
                    path,
                    1,
                    &format!("`{path}` names the secret `{name}`, and no workflow or action names a secret but those the stage states, which are none: a stored secret is a way to publish that the signed approval does not guard"),
                    "Take the secret out; a workflow that needs one names it in `SECRETS` of `tools/xtask/src/release/workflows.rs` in the same change.",
                ));
            }
        }
        let Ok(document) = parsed::document(text) else {
            continue;
        };
        let release = path == WORKFLOW;
        for grant in writes(document.get("permissions")) {
            found.push(Finding::new(
                LINT,
                path,
                1,
                &format!("`{path}` grants `{grant}` to every job, and no workflow grants a write to all its jobs, since a job that may write can make a release or push a tag"),
                "Grant `permissions: {}` to the workflow, and to each job what it needs to read.",
            ));
        }
        for (name, job) in parsed::jobs(&document) {
            let publishing = release && CHAIN.contains(&name);
            let line = parsed::line_of_job(text, name);
            for grant in writes(job.get("permissions")) {
                let admitted = publishing
                    || (release && name == ATTEST.0 && ATTEST.1.contains(&grant.as_str()));
                if !admitted {
                    found.push(Finding::new(
                        LINT,
                        path,
                        line,
                        &format!("`{path}` grants `{grant}` to the job `{name}`, and only the release's publishing jobs, and `attest` its identity token and its attestations, are granted a write, since a job that may write can make a release or push a tag"),
                        "Grant it `read`, or do the work in a publishing job of the release's workflow, after its signed approval.",
                    ));
                }
            }
            if bound(job) && !publishing {
                found.push(Finding::new(
                    LINT,
                    path,
                    line,
                    &format!("`{path}` binds the job `{name}` to the environment `{ENVIRONMENT}`, and only the release's publishing jobs are, since a registry's trusted publisher matches that environment"),
                    "Take `environment: release` off the job.",
                ));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::publish_only_in_the_release;

    /// The case's release workflow: a publishing job granted the identity
    /// token and bound to `release`, and `attest` granted its two writes.
    const RELEASE: &str = "permissions: {}\njobs:\n  publish-npm:\n    environment: release\n    permissions:\n      id-token: write\n  attest:\n    permissions:\n      contents: read\n      id-token: write\n      attestations: write\n";

    /// The case's other workflow, which reads, and whose step reads the
    /// outcome of a step named `secrets`, which is no secret.
    const OTHER: &str = "permissions: {}\njobs:\n  test:\n    permissions:\n      contents: read\n    steps:\n      - run: make\n        env:\n          SAID: ${{ steps.secrets.outcome }}\n";

    /// The messages of the findings of the two workflows, the second at
    /// `path` and holding `other`.
    fn said(path: &str, other: &str) -> Vec<String> {
        publish_only_in_the_release(&[
            (
                ".github/workflows/release.yml".to_owned(),
                RELEASE.to_owned(),
            ),
            (path.to_owned(), other.to_owned()),
        ])
        .into_iter()
        .map(|finding| finding.message)
        .collect()
    }

    /// Only the release's publishing jobs, and `attest` for its two, are
    /// granted a write or bound to `release`, and no file names a secret.
    ///
    /// Scenario: the release's workflow, whose publishing job is granted the
    /// identity token and bound to `release` and whose `attest` is granted its
    /// two writes, beside another workflow that only reads, and reads the
    /// outcome of a step named `secrets`; then that other
    /// workflow, in turn, with its job granted `contents: write`, with the
    /// whole workflow granted `write-all`, with its job bound to `release`,
    /// and naming a stored secret; and, apart, an action that names one; and
    /// `attest` granted `contents: write` too.
    ///
    /// Expected behavior:
    /// - the two workflows as they are give no finding, the step named
    ///   `secrets` named no secret;
    /// - each change gives exactly one finding, whose message is, whole, the
    ///   one beside it in the table.
    #[test]
    fn only_the_release_s_publishing_jobs_may_write_or_reach_a_trusted_publisher() {
        let other = ".github/workflows/extra.yml";
        assert_eq!(said(other, OTHER), Vec::<String>::new());
        let cases = [
            (
                other,
                OTHER.replace("contents: read", "contents: write"),
                "`.github/workflows/extra.yml` grants `contents` to the job `test`, and only the release's publishing jobs, and `attest` its identity token and its attestations, are granted a write, since a job that may write can make a release or push a tag.",
            ),
            (
                other,
                OTHER.replace("permissions: {}\n", "permissions: write-all\n"),
                "`.github/workflows/extra.yml` grants `write-all` to every job, and no workflow grants a write to all its jobs, since a job that may write can make a release or push a tag.",
            ),
            (
                other,
                OTHER.replace("  test:\n", "  test:\n    environment: release\n"),
                "`.github/workflows/extra.yml` binds the job `test` to the environment `release`, and only the release's publishing jobs are, since a registry's trusted publisher matches that environment.",
            ),
            (
                other,
                OTHER.replace("      - run: make\n", "      - run: make\n        env:\n          TOKEN: ${{ secrets.NPM_TOKEN }}\n"),
                "`.github/workflows/extra.yml` names the secret `NPM_TOKEN`, and no workflow or action names a secret but those the stage states, which are none: a stored secret is a way to publish that the signed approval does not guard.",
            ),
            (
                ".github/actions/up/action.yml",
                "runs:\n  using: composite\n  steps:\n    - run: echo ${{ secrets.TOKEN }}\n      shell: bash\n".to_owned(),
                "`.github/actions/up/action.yml` names the secret `TOKEN`, and no workflow or action names a secret but those the stage states, which are none: a stored secret is a way to publish that the signed approval does not guard.",
            ),
        ];
        for (path, text, words) in cases {
            assert_eq!(said(path, &text), [words], "{words}");
        }
        let attest = publish_only_in_the_release(&[(
            ".github/workflows/release.yml".to_owned(),
            RELEASE.replace("      contents: read\n", "      contents: write\n"),
        )]);
        assert_eq!(
            attest
                .into_iter()
                .map(|finding| finding.message)
                .collect::<Vec<_>>(),
            [
                "`.github/workflows/release.yml` grants `contents` to the job `attest`, and only the release's publishing jobs, and `attest` its identity token and its attestations, are granted a write, since a job that may write can make a release or push a tag."
            ]
        );
    }
}
