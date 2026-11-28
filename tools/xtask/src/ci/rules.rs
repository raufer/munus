// SPDX-License-Identifier: Apache-2.0
//! What the repository expects of the rules that GitHub applies to `main`,
//! held against the live ones, as GitHub's API gives them
//! (`GET /repos/{owner}/{repo}/rules/branches/main`), so that a rule changed
//! or never applied is found by the schedule:
//!
//! - the check `ci-ok` is required, from GitHub Actions' own app alone, and a
//!   branch is up to date with `main` before it merges;
//! - a pull request that someone other than a code owner of what it touches
//!   opens needs that owner's approval, which holds `.github/` and the tool:
//!   on a pull request GitHub runs the pull request's own workflow, and such
//!   a change to the gate waits for its owner; a change that the owner's own
//!   account opens is asked for no approval, as `GOVERNANCE.md` says;
//! - the history of `main` stays linear, and `main` is neither forced nor
//!   deleted.
//!
//! The API shows the rules in force and not who may bypass them; those the
//! owner reads in the ruleset itself.

use serde_json::Value;

use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure};

use super::{CHECK, WORKFLOW};

/// The id of every finding: the job that holds the rules.
pub const LINT: Staged = Staged::Rules;

/// The id of GitHub Actions' own app, the one that may report `ci-ok`.
pub const ACTIONS_APP: u64 = 15368;

/// Returns a finding for each expected rule that `rules`, the API's answer,
/// does not hold.
#[must_use]
pub fn missing(rules: &[Value]) -> Vec<Finding> {
    let of = |kind: &str| -> Vec<&Value> {
        rules
            .iter()
            .filter(|rule| rule.get("type").and_then(Value::as_str) == Some(kind))
            .filter_map(|rule| rule.get("parameters").or(Some(&Value::Null)))
            .collect()
    };
    let mut found = Vec::new();
    let checks = of("required_status_checks");
    let required = checks.iter().any(|parameters| {
        parameters
            .get("required_status_checks")
            .and_then(Value::as_array)
            .is_some_and(|listed| {
                listed.iter().any(|check| {
                    check.get("context").and_then(Value::as_str) == Some(CHECK)
                        && check.get("integration_id").and_then(Value::as_u64) == Some(ACTIONS_APP)
                })
            })
    });
    if !required {
        found.push(finding(&format!(
            "`main` does not require the check `{CHECK}` from GitHub Actions' app ({ACTIONS_APP})"
        )));
    }
    if !checks.iter().any(|parameters| {
        parameters
            .get("strict_required_status_checks_policy")
            .and_then(Value::as_bool)
            == Some(true)
    }) {
        found.push(finding(
            "`main` does not require a branch to be up to date before it merges",
        ));
    }
    if !of("pull_request").iter().any(|parameters| {
        parameters
            .get("require_code_owner_review")
            .and_then(Value::as_bool)
            == Some(true)
    }) {
        found.push(finding("`main` does not require the code owners' review"));
    }
    for (kind, what) in [
        (
            "required_linear_history",
            "`main` does not require a linear history",
        ),
        ("non_fast_forward", "`main` may be force-pushed"),
        ("deletion", "`main` may be deleted"),
    ] {
        if of(kind).is_empty() {
            found.push(finding(what));
        }
    }
    found
}

/// Judges the API's answer, as it printed it.
#[must_use]
pub fn judge(text: &str) -> Outcome {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(rules)) => {
            let mut outcome = Outcome::found(missing(&rules));
            outcome.settle();
            outcome
        }
        Ok(_) | Err(_) => Outcome::failed(ToolFailure::new(
            "xtask",
            "The rules of `main` cannot be read: the answer is not a JSON array.",
            "Write the answer of GitHub's API for the rules of `main` to the file, unchanged.",
        )),
    }
}

fn finding(what: &str) -> Finding {
    Finding::new(
        LINT,
        WORKFLOW,
        1,
        what,
        "Give the ruleset for `main` the rule this check names; the ruleset is the owner's to change.",
    )
}
