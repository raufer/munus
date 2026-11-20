// SPDX-License-Identifier: Apache-2.0
//! The gate in front of every publish. In the workflow, each job bound to the
//! environment `release` runs only when started by hand with `publish`, from
//! `main`, on a public repository, and its first step after the checkout is
//! `packaging/gate.py`, which refuses unless the environment is a gate; and
//! no other job but `attest` may mint a credential (`id-token: write`). The
//! gate itself is asked about two environments, one a gate whose run a
//! reviewer approved and one not, and must pass the first and refuse the
//! second for each of its four reasons.
//! Each finding falls on the workflow's job, or on the gate.

use crate::context::Context;
use crate::finding::{Finding, Outcome};
use crate::release::{LINT, WORKFLOW, script, unwritten};
use crate::system::System;

/// The gate's script, from the root.
pub const GATE: &str = "packaging/gate.py";

/// The step that runs the gate, as a publishing job writes it.
const GATE_STEP: &str = "run: python3 -I packaging/gate.py";

/// What a publishing job's `if:` holds, each in full.
const CONDITIONS: [&str; 4] = [
    "github.event_name == 'workflow_dispatch'",
    "inputs.publish",
    "github.ref == 'refs/heads/main'",
    "!github.event.repository.private",
];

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

/// What starts the workflow: by hand, and, while it lasts, a pull request's
/// label for one full dry run (`types: [labeled]`, every job gated on the
/// label `release-dry-run` through `plan` and `review`).
const TRIGGERS: [&str; 2] = ["workflow_dispatch", "pull_request"];

/// The one kind of a pull request's activity the temporary trigger takes.
const LABELED: &str = "types: [labeled]";

/// The finding of each trigger of the workflow's `text` but these, and of a
/// pull request's trigger of any kind but `labeled`.
#[must_use]
pub fn triggers(text: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut inside = false;
    let mut current = "";
    for (index, line) in text.lines().enumerate() {
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        if line == "on:" {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        if !line.is_empty() && !line.starts_with(' ') {
            break;
        }
        if let Some(key) = line
            .strip_prefix("  ")
            .and_then(|rest| rest.strip_suffix(':'))
        {
            if key.starts_with(' ') || key.starts_with('#') {
                continue;
            }
            current = key;
            if !TRIGGERS.contains(&key) {
                found.push(Finding::new(LINT, WORKFLOW, number, &format!("The workflow is started by `{key}`, and a release is started by hand alone"), "Take the trigger out: the release is `workflow_dispatch` alone, and a pull request is judged by the stage `release` of `cargo xtask verify`."));
            }
        } else if current == "pull_request"
            && line.trim().starts_with("types:")
            && line.trim() != LABELED
        {
            found.push(Finding::new(LINT, WORKFLOW, number, "A pull request starts the release's dry run on every push, and the one dry run of a pull request is started by its label", &format!("Give the trigger `{LABELED}`, with `plan` and `review` gated on the label `release-dry-run`, or take it out.")));
        }
    }
    let pull = text.lines().any(|line| line == "  pull_request:");
    if pull && !text.lines().any(|line| line.trim() == LABELED) {
        found.push(Finding::new(LINT, WORKFLOW, 1, "A pull request starts the release's dry run on every push, and the one dry run of a pull request is started by its label", &format!("Give the trigger `{LABELED}`, with `plan` and `review` gated on the label `release-dry-run`, or take it out.")));
    }
    found
}

/// One job of the workflow: its name, the line it starts at, and its lines.
struct Job<'a> {
    name: &'a str,
    line: u32,
    lines: Vec<&'a str>,
}

/// The jobs of a workflow's text, each a key two spaces in under `jobs:`.
fn jobs(text: &str) -> Vec<Job<'_>> {
    let mut found: Vec<Job<'_>> = Vec::new();
    let mut inside = false;
    for (index, line) in text.lines().enumerate() {
        if line == "jobs:" {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        let head = line
            .strip_prefix("  ")
            .and_then(|rest| rest.strip_suffix(':'));
        match head {
            Some(name) if !name.starts_with(' ') && !name.starts_with('#') => found.push(Job {
                name,
                line: u32::try_from(index + 1).unwrap_or(u32::MAX),
                lines: Vec::new(),
            }),
            Some(_) | None => {
                if let Some(job) = found.last_mut() {
                    job.lines.push(line);
                }
            }
        }
    }
    found
}

/// The finding of each job of the workflow's `text` that breaks the gate's
/// shape.
#[must_use]
pub fn shape(text: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    for job in jobs(text) {
        let gated = job
            .lines
            .iter()
            .any(|line| line.trim() == "environment: release");
        let mints = job
            .lines
            .iter()
            .any(|line| line.trim().starts_with("id-token: write"));
        if !gated {
            if mints && job.name != SIGNER {
                found.push(at_job(&job, "may mint a credential (`id-token: write`) outside the environment `release`", "Bind the job to `environment: release` with the publishing jobs' `if:` and gate, or take `id-token: write` away."));
            }
            continue;
        }
        let condition = job
            .lines
            .iter()
            .find_map(|line| line.trim().strip_prefix("if: "))
            .unwrap_or_default();
        let missing: Vec<&str> = CONDITIONS
            .into_iter()
            .filter(|wanted| !condition.contains(wanted))
            .collect();
        if !missing.is_empty() {
            found.push(at_job(
                &job,
                &format!("publishes without `{}` in its `if:`", missing.join("`, `")),
                &format!("Give the job `if: ${{{{ {} }}}}`.", CONDITIONS.join(" && ")),
            ));
        }
        let steps: Vec<Vec<&str>> = job
            .lines
            .iter()
            .skip_while(|line| line.trim() != "steps:")
            .skip(1)
            .fold(Vec::new(), |mut steps: Vec<Vec<&str>>, line| {
                if line.trim_start().starts_with("- ") || steps.is_empty() {
                    steps.push(Vec::new());
                }
                if let Some(step) = steps.last_mut() {
                    step.push(line);
                }
                steps
            });
        let checkout = steps.first().is_some_and(|step| {
            step.iter()
                .any(|line| line.contains("uses: actions/checkout@"))
        });
        let gate = steps
            .get(1)
            .is_some_and(|step| step.iter().any(|line| line.trim() == GATE_STEP));
        if !checkout || !gate {
            found.push(at_job(&job, &format!("does not run `{GATE}` as its first step after the checkout, so nothing refuses an environment that is no gate"), &format!("Make the job's first step the checkout and its second `{GATE_STEP}`, with `GH_TOKEN` and the job's `actions: read`.")));
        }
    }
    found
}

fn at_job(job: &Job<'_>, what: &str, fix: &str) -> Finding {
    Finding::new(
        LINT,
        WORKFLOW,
        job.line,
        &format!("The job `{}` {what}", job.name),
        fix,
    )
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
    let folder = context.scratch(LINT).join("gate");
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

    #[test]
    fn the_release_is_started_by_hand_or_by_the_one_label_alone() {
        let by_hand = "on:\n  workflow_dispatch:\n    inputs: {}\n\npermissions: {}\n";
        let labeled = "on:\n  workflow_dispatch:\n  pull_request:\n    types: [labeled]\n\njobs:\n";

        assert_eq!(triggers(by_hand), Vec::new());
        assert_eq!(triggers(labeled), Vec::new());
        let push = triggers("on:\n  workflow_dispatch:\n  push:\n    branches: [main]\n");
        assert_eq!(push.len(), 1);
        assert!(push[0].message.contains("started by `push`"));
        let every = triggers("on:\n  pull_request:\n    types: [opened, synchronize]\n");
        assert_eq!(every.len(), 2, "{every:?}");
        assert_eq!(triggers("on:\n  pull_request:\n").len(), 1);
    }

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
