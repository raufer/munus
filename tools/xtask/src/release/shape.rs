// SPDX-License-Identifier: Apache-2.0
//! The gate in front of every publish. In the workflow, each job bound to the
//! environment `release` runs only when started by hand with `publish`, from
//! `main`, on a public repository, and the rehearsal of the tag only when
//! started so with `rehearse` and without `publish`, so that no run holds
//! both; the first step of each after the checkout is
//! `packaging/gate.py`, which refuses unless the environment is a gate; and
//! no other job but `attest` may mint a credential (`id-token: write`). The
//! gate itself is asked about two environments, one a gate whose run a
//! reviewer approved and one not, and must pass the first and refuse the
//! second for each of its four reasons.
//! Each finding falls on the workflow's job, or on the gate.

use serde_json::Value;

use crate::context::Context;
use crate::finding::{Finding, Outcome};
use crate::release::{LINT, WORKFLOW, parsed, script, unwritten};
use crate::system::System;

/// The gate's script, from the root.
pub const GATE: &str = "packaging/gate.py";

/// The command that runs the gate, as a publishing job's step runs it.
const GATE_RUN: &str = "python3 -I packaging/gate.py";

/// What a publishing job's `if:` holds, each in full.
const CONDITIONS: [&str; 4] = [
    "github.event_name == 'workflow_dispatch'",
    "inputs.publish",
    "github.ref == 'refs/heads/main'",
    "!github.event.repository.private",
];

/// What the rehearsal's `if:` holds, each in full.
const REHEARSAL_CONDITIONS: [&str; 5] = [
    "github.event_name == 'workflow_dispatch'",
    "inputs.rehearse",
    "!inputs.publish",
    "github.ref == 'refs/heads/main'",
    "!github.event.repository.private",
];

/// The job that rehearses the tag's line, bound to the environment.
pub const REHEARSER: &str = "rehearse-tag";

/// The rehearsal's one condition, exactly: started by hand with `rehearse`
/// and without `publish`, from `main`, on a public repository.
pub const REHEARSAL: &str = "${{ github.event_name == 'workflow_dispatch' && inputs.rehearse && !inputs.publish && github.ref == 'refs/heads/main' && !github.event.repository.private }}";

/// The one job that mints a credential outside the environment: it signs
/// the attestations, and publishes nothing.
const SIGNER: &str = "attest";

/// An environment that is a gate, and its branch policies, as GitHub
/// answers them.
pub const GATE_ENVIRONMENT: &str = r#"{"name":"release","can_admins_bypass":false,"protection_rules":[{"type":"required_reviewers","prevent_self_review":false,"reviewers":[{"type":"User","reviewer":{"login":"owner"}}]}],"deployment_branch_policy":{"protected_branches":false,"custom_branch_policies":true}}"#;
/// The branch policies of the environment that is a gate: `main` alone.
pub const GATE_POLICIES: &str =
    r#"{"total_count":1,"branch_policies":[{"name":"main","type":"branch"}]}"#;

/// One that is not, for each of the three reasons.
pub const OPEN_ENVIRONMENT: &str =
    r#"{"name":"release","protection_rules":[],"deployment_branch_policy":null}"#;

/// A run's approvals, as GitHub answers them: one approval for the
/// environment.
pub const APPROVED: &str = r#"[{"state":"approved","environments":[{"name":"release"}],"user":{"login":"owner"},"comment":""}]"#;

/// A run's approvals when no one approved it.
pub const UNAPPROVED: &str = "[]";

/// What starts the workflow: by hand, alone.
const TRIGGER: &str = "workflow_dispatch";

/// The publishing jobs' one condition, exactly: started by hand with
/// `publish`, from `main`, on a public repository.
pub const CONDITION: &str = "${{ github.event_name == 'workflow_dispatch' && inputs.publish && github.ref == 'refs/heads/main' && !github.event.repository.private }}";

/// The finding of the workflow's `text` when it cannot be parsed.
fn unread(why: &str) -> Finding {
    Finding::new(
        LINT,
        WORKFLOW,
        1,
        &format!("The workflow is not one YAML document that the stage can read: {why}"),
        "Write it as one YAML document, each key once, with no merge key (`<<`), anchor (`&`) or alias (`*`).",
    )
}

/// The findings of `rule` on the parsed workflow; none when the text is
/// empty, as when the workflow cannot be read; the finding of a text that
/// cannot be parsed.
fn judged(text: &str, rule: fn(&str, &Value) -> Vec<Finding>) -> Vec<Finding> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    match parsed::document(text) {
        Ok(document) => rule(text, &document),
        Err(why) => vec![unread(&why)],
    }
}

/// The finding of each trigger of the workflow's `text` but `TRIGGER`,
/// however its key `on` is quoted.
#[must_use]
pub fn triggers(text: &str) -> Vec<Finding> {
    judged(text, triggers_in)
}

/// The triggers' findings in the parsed `document` of `text`.
fn triggers_in(text: &str, document: &Value) -> Vec<Finding> {
    let on = document.get("on");
    let keys: Vec<&str> = match on {
        Some(Value::Object(events)) => events.keys().map(String::as_str).collect(),
        Some(other) => parsed::names(Some(other)),
        None => Vec::new(),
    };
    let line = text
        .lines()
        .position(|line| matches!(line.trim_end(), "on:" | "'on':" | "\"on\":"))
        .map_or(1, |index| u32::try_from(index + 2).unwrap_or(u32::MAX));
    let fix = "Take the trigger out: the release is `workflow_dispatch` alone, and a pull request is judged by the stage `release` of `cargo xtask verify`.";
    let mut found: Vec<Finding> = keys
        .iter()
        .filter(|key| **key != TRIGGER)
        .map(|key| {
            Finding::new(
                LINT,
                WORKFLOW,
                line,
                &format!(
                    "The workflow is started by `{key}`, and a release is started by hand alone"
                ),
                fix,
            )
        })
        .collect();
    if !keys.contains(&TRIGGER) {
        found.push(Finding::new(
            LINT,
            WORKFLOW,
            line,
            "The workflow is not started by hand (`workflow_dispatch`)",
            fix,
        ));
    }
    found
}

/// The finding of each job of the workflow's `text` that breaks the gate's
/// shape: a job bound to the environment `release` has exactly
/// [`CONDITION`] as its `if:`, nothing that lets a failure through, its
/// checkout first and the gate second; no other job but `attest` may mint a
/// credential.
#[must_use]
pub fn shape(text: &str) -> Vec<Finding> {
    judged(text, shape_in)
}

/// What is wrong with the `if:` of the job `id` bound to the environment, and
/// how to mend it: the rehearsal's is exactly [`REHEARSAL`], every other's
/// exactly [`CONDITION`], so that no run holds the rehearsal and a publish.
fn unconditioned(id: &str, condition: &str) -> Option<(String, String)> {
    let (wanted, exact, what): (&[&str], &str, &str) = if id == REHEARSER {
        (
            &REHEARSAL_CONDITIONS,
            REHEARSAL,
            "the rehearsal's condition",
        )
    } else {
        (&CONDITIONS, CONDITION, "the publishing condition")
    };
    let missing: Vec<&str> = wanted
        .iter()
        .copied()
        .filter(|wanted| !condition.contains(wanted))
        .collect();
    let fix = format!("Give the job exactly `if: {exact}`.");
    if !missing.is_empty() {
        return Some((
            format!("publishes without `{}` in its `if:`", missing.join("`, `")),
            fix,
        ));
    }
    let bare = exact.trim_start_matches("${{ ").trim_end_matches(" }}");
    (condition.trim() != exact && condition.trim() != bare).then(|| {
        (
            format!("publishes on `if: {condition}`, which is not exactly {what}, so a run could hold the rehearsal and a publish both"),
            fix,
        )
    })
}

/// The gate's findings in the parsed `document` of `text`.
fn shape_in(text: &str, document: &Value) -> Vec<Finding> {
    let mut found = Vec::new();
    for (id, job) in parsed::jobs(document) {
        let at = |what: &str, fix: &str| {
            Finding::new(
                LINT,
                WORKFLOW,
                parsed::line_of_job(text, id),
                &format!("The job `{id}` {what}"),
                fix,
            )
        };
        // GitHub matches an environment's name in any case.
        let gated = job
            .get("environment")
            .and_then(Value::as_str)
            .or_else(|| job.pointer("/environment/name").and_then(Value::as_str))
            .is_some_and(|named| named.eq_ignore_ascii_case("release"));
        let mints = parsed::permissions(job)
            .get("id-token")
            .and_then(Value::as_str)
            == Some("write");
        if !gated {
            if mints && id != SIGNER {
                found.push(at("may mint a credential (`id-token: write`) outside the environment `release`", "Bind the job to `environment: release` with the publishing jobs' `if:` and gate, or take `id-token: write` away."));
            }
            continue;
        }
        if let Some((what, fix)) = unconditioned(
            id,
            job.get("if").and_then(Value::as_str).unwrap_or_default(),
        ) {
            found.push(at(&what, &fix));
        }
        let steps = parsed::steps(job);
        let lets_through = job.get("continue-on-error").is_some()
            || steps
                .iter()
                .any(|step| step.get("continue-on-error").is_some());
        if lets_through {
            found.push(at(
                "lets a failure through (`continue-on-error`)",
                "Take `continue-on-error` out of the job and its steps.",
            ));
        }
        let checkout = steps
            .first()
            .and_then(|step| step.get("uses"))
            .and_then(Value::as_str)
            .is_some_and(|uses| uses.starts_with("actions/checkout@"));
        let gate = steps
            .get(1)
            .and_then(|step| step.get("run"))
            .and_then(Value::as_str)
            .map(str::trim)
            == Some(GATE_RUN);
        if !checkout || !gate {
            found.push(at(&format!("does not run `{GATE}` as its first step after the checkout, so nothing refuses an environment that is no gate"), &format!("Make the job's first step the checkout and its second `run: {GATE_RUN}`, with `GH_TOKEN` and the job's `actions: read`.")));
        }
    }
    found
}

/// The finding of a gate that passes an open environment or refuses a
/// closed one, given what it printed and whether it passed, for each.
#[must_use]
pub fn gate_answers(closed: (bool, &str), open: (bool, &str)) -> Vec<Finding> {
    let mut found = Vec::new();
    let fix = "Make `packaging/gate.py` refuse an environment without required reviewers, with deployments not limited to `main` alone, or with a bypass for administrators, and a run no reviewer approved; and pass an approved run of one with none of the three.";
    if !closed.0 {
        found.push(Finding::new(
            LINT,
            GATE,
            1,
            &format!(
                "The gate refuses an environment that is a gate: {}",
                closed.1.trim()
            ),
            fix,
        ));
    }
    let refusals = open
        .1
        .lines()
        .filter(|line| line.contains("is no gate:"))
        .count();
    if open.0 || refusals != 4 {
        found.push(Finding::new(LINT, GATE, 1, &format!("The gate gives {refusals} refusals of four, and passes: {}, an environment with no reviewer, no branch policy and no word on administrators, for a run no one approved", open.0), fix));
    }
    found
}

/// One answer of the gate: whether it passed, and what it printed.
pub type Answer = (bool, String);

/// Asks the gate about the two environments, written under the stage's
/// folder of the target directory; returns each answer.
///
/// # Errors
///
/// Returns the outcome of a file that cannot be written, or of `uv` that
/// cannot start.
pub fn ask_gate(context: &Context, system: &dyn System) -> Result<(Answer, Answer), Outcome> {
    let folder = context.scratch(LINT.id()).join("gate");
    let written = [
        ("closed.json", GATE_ENVIRONMENT),
        ("open.json", OPEN_ENVIRONMENT),
        ("policies.json", GATE_POLICIES),
        ("approved.json", APPROVED),
        ("unapproved.json", UNAPPROVED),
    ];
    for (name, text) in written {
        system
            .write(&folder.join(name), text)
            .map_err(|why| unwritten(&why))?;
    }
    let path = |name: &str| folder.join(name).display().to_string();
    let policies = path("policies.json");
    let ask = |environment: &str, approvals: &str| -> Result<Answer, Outcome> {
        let args = ["--from", &path(environment), &policies, &path(approvals)];
        let (_, output) = script(context, system, GATE, &args)?;
        Ok((output.succeeded(), output.stdout))
    };
    Ok((
        ask("closed.json", "approved.json")?,
        ask("open.json", "unapproved.json")?,
    ))
}

#[cfg(test)]
mod tests {
    use super::{gate_answers, shape, triggers};

    const JOB: &str = "jobs:\n  publish-x:\n    if: ${{ github.event_name == 'workflow_dispatch' && inputs.publish && github.ref == 'refs/heads/main' && !github.event.repository.private }}\n    environment: release\n    permissions:\n      id-token: write\n    steps:\n      - uses: actions/checkout@abc # v7\n        with:\n          persist-credentials: false\n      - name: Refuse unless the environment `release` is a gate\n        run: python3 -I packaging/gate.py\n      - run: publish\n";

    /// The rule on triggers passes a workflow started by hand alone, and finds
    /// one with another trigger.
    ///
    /// Scenario: a workflow started by `workflow_dispatch` alone; one started
    /// by it and by a `push` to a branch; and one started by it and by
    /// `pull_request`.
    ///
    /// Expected behavior:
    /// - by hand alone gives no finding;
    /// - with `push`, one finding, whose message holds ``started by `push` ``;
    /// - with `pull_request`, one finding, whose message holds
    ///   ``started by `pull_request` ``.
    #[test]
    fn the_release_is_started_by_hand_alone() {
        let by_hand = "on:\n  workflow_dispatch:\n    inputs: {}\n\npermissions: {}\n";
        let dry_run =
            "on:\n  workflow_dispatch:\n  push:\n    branches: [release-dry-run]\n\njobs:\n";

        assert_eq!(triggers(by_hand), Vec::new());
        let push = triggers(dry_run);
        assert_eq!(push.len(), 1);
        assert!(push[0].message.contains("started by `push`"));
        let pull = triggers("on:\n  workflow_dispatch:\n  pull_request:\n    types: [labeled]\n");
        assert_eq!(pull.len(), 1);
        assert!(pull[0].message.contains("started by `pull_request`"));
    }

    /// The rule on publishing jobs passes one that runs from `main`, on a
    /// public repository, behind the gate, and finds one without the public
    /// repository, the gate, the gate first, or the environment.
    ///
    /// Scenario: a publishing job whose `if:` asks for a start by hand with
    /// `publish`, the ref `refs/heads/main` and a repository that is not
    /// private; in the environment `release`, with `id-token: write`; whose
    /// first step after the checkout runs `packaging/gate.py`. Then copies of
    /// it without `!github.event.repository.private` in its `if:`; with the
    /// gate run with `--report`; with another step before the gate, in the
    /// environment as written and as `Release`; and without the environment;
    /// and the same job named `attest`, without the environment.
    ///
    /// Expected behavior:
    /// - the job as written gives no finding;
    /// - without the condition, one finding, whose message holds
    ///   ``without `!github.event.repository.private` ``;
    /// - with `--report`, the first finding's message holds
    ///   ``does not run `packaging/gate.py` ``;
    /// - with a step before the gate, in either case of the environment's
    ///   name, the first finding's message holds
    ///   `as its first step after the checkout`;
    /// - without the environment, the first finding's message holds
    ///   `may mint a credential`;
    /// - the job `attest`, without the environment, gives no finding.
    #[test]
    fn a_publishing_job_runs_from_main_on_a_public_repository_behind_the_gate() {
        assert_eq!(shape(JOB), Vec::new());

        let public = shape(&JOB.replace(" && !github.event.repository.private", ""));
        assert_eq!(public.len(), 1);
        assert!(
            public[0]
                .message
                .contains("without `!github.event.repository.private`")
        );
        let ungated = shape(&JOB.replace(
            "python3 -I packaging/gate.py",
            "python3 -I packaging/gate.py --report",
        ));
        assert!(
            ungated[0]
                .message
                .contains("does not run `packaging/gate.py`")
        );
        let late = shape(&JOB.replace(
            "      - name: Refuse",
            "      - run: other\n      - name: Refuse",
        ));
        assert!(
            late[0]
                .message
                .contains("as its first step after the checkout")
        );
        let capitals = shape(
            &JOB.replace("environment: release", "environment: Release")
                .replace(
                    "      - name: Refuse",
                    "      - run: other\n      - name: Refuse",
                ),
        );
        assert!(
            capitals[0]
                .message
                .contains("as its first step after the checkout")
        );
        let outside = shape(&JOB.replace("    environment: release\n", ""));
        assert!(outside[0].message.contains("may mint a credential"));
        assert_eq!(
            shape(
                &JOB.replace("publish-x", "attest")
                    .replace("    environment: release\n", "")
            ),
            Vec::new()
        );
    }

    /// The judge of the gate's answers gives no finding when the gate passed
    /// the approved run of a gate and refused the open one's unapproved run
    /// with four lines, and one finding otherwise.
    ///
    /// Scenario: the gate's two answers, whether it passed and what it printed:
    /// one for an approved run of an environment that is a gate, and one for an
    /// unapproved run of an open environment, refused with four lines that each
    /// say it is no gate; then the first refused; the second passed; and the
    /// second refused with one such line alone.
    ///
    /// Expected behavior:
    /// - the first passed and the second refused with four lines give no
    ///   finding;
    /// - the first refused gives one finding;
    /// - the second passed gives one finding;
    /// - the second refused with one line gives one finding.
    #[test]
    fn a_gate_passes_an_approved_gate_and_refuses_an_open_unapproved_one_four_times() {
        let four = "x is no gate: a\nx is no gate: b\nx is no gate: c\nx is no gate: d\n";

        assert_eq!(gate_answers((true, ""), (false, four)), Vec::new());
        assert_eq!(gate_answers((false, "no"), (false, four)).len(), 1);
        assert_eq!(gate_answers((true, ""), (true, four)).len(), 1);
        assert_eq!(
            gate_answers((true, ""), (false, "x is no gate: a\n")).len(),
            1
        );
    }
}
