// SPDX-License-Identifier: Apache-2.0
//! What a run of the workflow is due, from the event that started it and the
//! change it judges:
//!
//! | Job | Due |
//! |---|---|
//! | `plan` | always: it is this decision |
//! | `verify` | on a pull request and on a push to `main` |
//! | `advisories` | on the schedule, and on a change to a manifest, the lockfile or `deny.toml` |
//! | `rules` | on the schedule: it holds the rules of `main`, which no change moves |
//!
//! The plan fails closed: a change that cannot be read, an empty change, or a
//! change to the workflows, the actions or this code owes everything a change
//! can owe. The advisories are the one check that needs the network: a new
//! advisory can turn red a change that touched no dependency, so a change
//! that touches none is not due it, and the schedule finds it instead.

use crate::changed::Change;

/// The jobs that every run is due.
const ALWAYS: [&str; 1] = ["plan"];

/// The name of a manifest, whose change anywhere in the tree makes the
/// advisories due.
const MANIFEST: &str = "Cargo.toml";

/// The lockfile and the dependency policy, at the root, whose change makes the
/// advisories due.
const DEPENDENCIES: [&str; 2] = ["Cargo.lock", "deny.toml"];

/// What decides and runs the plan: a change under any of them owes
/// everything, since it may change what is owed.
const PLANNERS: [&str; 3] = [".github/", "tools/xtask/src/ci/", "tools/xtask/tests/ci/"];

/// Returns the jobs that a run started by `event` is due, given the change it
/// judges, in the workflow's order.
///
/// # Errors
///
/// Returns why, as a sentence, when `event` is one the workflow does not
/// answer, so that a new trigger is decided here first.
pub fn due(event: &str, change: &Change) -> Result<Vec<&'static str>, String> {
    let mut due = ALWAYS.to_vec();
    match event {
        "pull_request" | "push" => {
            due.push("verify");
            if everything(change) || dependencies(change) {
                due.push("advisories");
            }
        }
        "schedule" => due.extend(["advisories", "rules"]),
        other => {
            return Err(format!(
                "The event `{other}` is not one that `{}` answers: `pull_request`, `push` and `schedule`.",
                super::WORKFLOW
            ));
        }
    }
    Ok(due)
}

/// Returns whether the change owes everything: it cannot be read, it is
/// empty, or it touches what plans.
fn everything(change: &Change) -> bool {
    match change {
        Change::Unknown(_) => true,
        Change::Known { paths, .. } => {
            paths.is_empty()
                || paths.iter().any(|changed| {
                    PLANNERS
                        .iter()
                        .any(|planner| changed.path.starts_with(planner))
                })
        }
    }
}

/// Returns whether the change touches a dependency.
fn dependencies(change: &Change) -> bool {
    match change {
        Change::Unknown(_) => true,
        Change::Known { paths, .. } => paths.iter().any(|changed| {
            let name = changed.path.rsplit('/').next().unwrap_or_default();
            name == MANIFEST || DEPENDENCIES.contains(&changed.path.as_str())
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::due;
    use crate::changed::{Change, Changed};

    fn change(paths: &[&str]) -> Change {
        Change::Known {
            base: "main".to_owned(),
            from: "0123456789ab".to_owned(),
            paths: paths
                .iter()
                .map(|path| Changed {
                    path: (*path).to_owned(),
                    deleted: false,
                })
                .collect(),
        }
    }

    #[test]
    fn a_change_that_touches_no_dependency_is_due_verify_alone() {
        assert_eq!(
            due("pull_request", &change(&["crates/wire/src/lib.rs"])),
            Ok(vec!["plan", "verify"])
        );
        assert_eq!(
            due("pull_request", &change(&["docs/Cargo.lock.md"])),
            Ok(vec!["plan", "verify"])
        );
    }

    #[test]
    fn a_manifest_the_lockfile_or_the_policy_makes_the_advisories_due() {
        for path in [
            "crates/wire/Cargo.toml",
            "Cargo.lock",
            "deny.toml",
            "Cargo.toml",
        ] {
            assert_eq!(
                due("push", &change(&[path])),
                Ok(vec!["plan", "verify", "advisories"]),
                "{path}"
            );
        }
    }

    #[test]
    fn an_unread_an_empty_or_a_planner_s_change_owes_everything() {
        let everything = Ok(vec!["plan", "verify", "advisories"]);
        assert_eq!(
            due("push", &Change::Unknown("no git".to_owned())),
            everything
        );
        assert_eq!(due("pull_request", &change(&[])), everything);
        for path in [
            ".github/workflows/ci.yml",
            ".github/actions/release-tool/action.yml",
            "tools/xtask/src/ci/plan.rs",
            "tools/xtask/tests/ci/main.rs",
        ] {
            assert_eq!(due("pull_request", &change(&[path])), everything, "{path}");
        }
    }

    #[test]
    fn the_schedule_is_due_the_advisories_and_the_rules_and_another_event_is_refused() {
        assert_eq!(
            due("schedule", &change(&["README.md"])),
            Ok(vec!["plan", "advisories", "rules"])
        );
        let refused = due("pull_request_target", &change(&[]))
            .map_err(|why| why.contains("`pull_request_target`"));
        assert_eq!(refused, Err(true));
    }
}
