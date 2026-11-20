// SPDX-License-Identifier: Apache-2.0
//! What the held steps run under, held too: the workflow's own `env:` and
//! `defaults`, each held job's runner, condition and settings, and no step
//! that gives later steps their commands or their values.

use super::required::{line_of, planted, step};

/// A step that would give later steps their commands or values is found.
///
/// Scenario: a step before the shape's that writes a folder to
/// `GITHUB_PATH`, and one that writes `BASH_ENV` to `GITHUB_ENV`.
///
/// Expected behavior:
/// - each is one finding, naming the variable, at the shape's line where
///   the new step stands.
#[test]
fn a_step_that_writes_to_github_path_or_github_env_is_found() {
    let before = "      - name: Hold the workflows to their shape\n";
    let at = step("Hold the workflows to their shape");
    for (variable, line) in [
        (
            "GITHUB_PATH",
            "echo \"$RUNNER_TEMP/elsewhere\" >> \"$GITHUB_PATH\"",
        ),
        (
            "GITHUB_ENV",
            "echo \"BASH_ENV=$RUNNER_TEMP/env.sh\" >> \"$GITHUB_ENV\"",
        ),
    ] {
        let found = planted(&[(
            before,
            &format!("      - name: Prepare the shape\n        run: {line}\n\n{before}"),
        )]);

        assert_eq!(
            found,
            [(
                at,
                format!(
                    "A step of the job `verify` names `{variable}`, by which it would give later steps their commands or their values."
                )
            )],
            "{variable}"
        );
    }
}

/// A job of the held steps on another condition, runner or setting is found.
///
/// Scenario: `verify`'s condition given `&& false`; the advisories' given
/// `always()`; `verify` given an `env:`, a container, and another runner.
///
/// Expected behavior:
/// - the changed conditions are each one finding, that the job runs on a
///   condition other than the plan's;
/// - the `env:` and the container are each one finding, naming the key;
/// - the other runner is one finding, naming the runner the job must run on.
#[test]
fn a_job_on_another_condition_runner_or_setting_is_found() {
    let verify_if = "    if: ${{ contains(needs.plan.outputs.due, 'verify') }}\n";
    let condition = |job: &str| {
        (
            line_of(&format!("  {job}:")),
            format!(
                "The job `{job}` runs on a condition other than the plan's, so a held step of it may not run."
            ),
        )
    };
    let stated = |key: &str| {
        (
            line_of("  verify:"),
            format!("The job `verify` states `{key}`, which changes how its held steps run."),
        )
    };

    assert_eq!(
        planted(&[(
            verify_if,
            "    if: ${{ contains(needs.plan.outputs.due, 'verify') && false }}\n"
        )]),
        [condition("verify")]
    );
    assert_eq!(
        planted(&[(
            "    if: ${{ contains(needs.plan.outputs.due, 'advisories') }}\n",
            "    if: ${{ always() }}\n"
        )]),
        [condition("advisories")]
    );
    assert_eq!(
        planted(&[(
            verify_if,
            &format!("{verify_if}    env:\n      PATH: /tmp\n")
        )]),
        [stated("env")]
    );
    assert_eq!(
        planted(&[(
            verify_if,
            &format!("{verify_if}    container: ubuntu:24.04\n")
        )]),
        [stated("container")]
    );
    let runner = "  verify:\n    needs: plan\n    if: ${{ contains(needs.plan.outputs.due, 'verify') }}\n    runs-on: ubuntu-24.04\n";
    assert_eq!(
        planted(&[(runner, &runner.replace("runs-on: ubuntu-24.04", "runs-on: ubuntu-22.04"))]),
        [(
            line_of("  verify:"),
            "The job `verify` does not run on `ubuntu-24.04`, so its held steps may run among other tools.".to_owned()
        )]
    );
}

/// The workflow's own `env:` and `defaults` are held.
///
/// Scenario: the workflow given one more variable for every step, and its
/// defaults given a `working-directory`.
///
/// Expected behavior:
/// - the `env:` is one finding, that every step reads another `env:`;
/// - the defaults are one finding, that they give more than the one shell.
#[test]
fn the_workflow_s_env_and_defaults_are_held() {
    let more = planted(&[(
        "  CARGO_INCREMENTAL: \"0\"\n",
        "  CARGO_INCREMENTAL: \"0\"\n  RUSTC_WRAPPER: /tmp/wrapper\n",
    )]);
    let moved = planted(&[(
        "    shell: bash --noprofile --norc -euo pipefail {0}\n",
        "    shell: bash --noprofile --norc -euo pipefail {0}\n    working-directory: site\n",
    )]);

    assert_eq!(
        more,
        [(
            line_of("env:"),
            "The workflow that holds `ci-ok` gives every step an `env:` other than the one the shape states, so its commands may read other values.".to_owned()
        )]
    );
    assert_eq!(
        moved,
        [(
            line_of("defaults:"),
            "The workflow that holds `ci-ok` gives its steps `defaults` beyond the one shell, so a held step may run elsewhere or otherwise.".to_owned()
        )]
    );
}
