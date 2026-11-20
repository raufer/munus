// SPDX-License-Identifier: Apache-2.0
//! The shape of the workflows: the repository's own workflow and actions pass,
//! and each way of weakening the gate, planted in a copy of the workflow, is a
//! finding at its line.

use xtask::ci::shape::findings;

/// The repository's workflow and actions, as committed.
const CI: &str = include_str!("../../../../.github/workflows/ci.yml");
const CARGO_TOOL: &str = include_str!("../../../../.github/actions/cargo-tool/action.yml");
const RELEASE_TOOL: &str = include_str!("../../../../.github/actions/release-tool/action.yml");

const PATH: &str = ".github/workflows/ci.yml";

/// The heads of the findings of the workflow with `old` replaced by `new`,
/// once.
fn planted(old: &str, new: &str) -> Vec<String> {
    assert_eq!(CI.matches(old).count(), 1, "{old}");
    findings(PATH, &CI.replacen(old, new, 1))
        .into_iter()
        .map(|finding| format!("{}:{}: {}", finding.path, finding.line, finding.message))
        .collect()
}

#[test]
fn the_repository_s_workflow_and_actions_hold_their_shape() {
    assert_eq!(findings(PATH, CI), Vec::new());
    assert_eq!(
        findings(".github/actions/cargo-tool/action.yml", CARGO_TOOL),
        Vec::new()
    );
    assert_eq!(
        findings(".github/actions/release-tool/action.yml", RELEASE_TOOL),
        Vec::new()
    );
}

#[test]
fn ci_ok_that_does_not_run_always_or_does_not_need_every_job_is_found() {
    let skipped = planted(
        "    needs: [plan, verify, advisories, rules]\n    if: ${{ always() }}\n",
        "    needs: [plan, verify, advisories, rules]\n",
    );
    let unneeded = planted(
        "    needs: [plan, verify, advisories, rules]\n",
        "    needs: [plan, advisories, rules]\n",
    );

    assert_eq!(skipped.len(), 1);
    assert!(
        skipped[0].contains("The job `ci-ok` does not run `if: always()`"),
        "{skipped:?}"
    );
    assert_eq!(unneeded.len(), 1);
    assert!(
        unneeded[0].contains("The job `ci-ok` does not need `verify`"),
        "{unneeded:?}"
    );
}

#[test]
fn a_job_without_a_timeout_or_permissions_is_found() {
    let timeout = planted(
        "    # One request to the API.\n    timeout-minutes: 5\n",
        "    # One request to the API.\n",
    );
    let permissions = planted(
        "    timeout-minutes: 5\n    permissions:\n      contents: read\n",
        "    timeout-minutes: 5\n",
    );

    assert_eq!(timeout.len(), 1);
    assert!(
        timeout[0].contains("The job `rules` states no `timeout-minutes`"),
        "{timeout:?}"
    );
    assert_eq!(permissions.len(), 1);
    assert!(
        permissions[0].contains("The job `rules` states no `permissions`"),
        "{permissions:?}"
    );
}

#[test]
fn an_unpinned_action_and_a_checkout_that_keeps_its_credentials_are_found() {
    let unpinned = planted(
        "        uses: actions/setup-node@949feb2413d6458794dcd2491c4babbbce0c15c1 # v7.1.0",
        "        uses: actions/setup-node@v7",
    );
    let credentials = planted(
        "          sparse-checkout: .github/workflows\n          persist-credentials: false\n",
        "          sparse-checkout: .github/workflows\n",
    );

    assert_eq!(unpinned.len(), 1);
    assert!(
        unpinned[0].contains("`actions/setup-node@v7` is not pinned by a full commit hash"),
        "{unpinned:?}"
    );
    assert_eq!(credentials.len(), 1);
    assert!(
        credentials[0].contains("The checkout keeps its credentials on disk"),
        "{credentials:?}"
    );
}

#[test]
fn a_stranger_s_trigger_a_path_filter_and_a_failure_let_through_are_found() {
    let target = planted("on:\n  pull_request:\n", "on:\n  pull_request_target:\n");
    let filtered = planted(
        "  push:\n    branches: [main]\n",
        "  push:\n    branches: [main]\n    paths: [\"crates/**\"]\n",
    );
    let tolerated = planted(
        "      - name: Check the advisories\n",
        "      - name: Check the advisories\n        continue-on-error: true\n",
    );

    assert!(
        target.len() == 1 && target[0].contains("`pull_request_target`"),
        "{target:?}"
    );
    assert!(
        filtered.len() == 1 && filtered[0].contains("A path filter"),
        "{filtered:?}"
    );
    assert!(
        tolerated.len() == 1 && tolerated[0].contains("`continue-on-error`"),
        "{tolerated:?}"
    );
}

#[test]
fn an_expression_in_a_script_no_top_permissions_and_no_strict_shell_are_found() {
    let injected = planted(
        "        run: cargo xtask verify --base \"$BASE\" | tee \"$RUNNER_TEMP/findings\"",
        "        run: cargo xtask verify --base \"${{ github.event.pull_request.base.sha }}\"",
    );
    let open = planted("permissions: {}\n", "permissions: read-all\n");
    let lax = planted(
        "    shell: bash --noprofile --norc -euo pipefail {0}\n",
        "    shell: bash\n",
    );

    assert!(
        injected.len() == 1
            && injected[0].contains("An expression is written inside a `run:` script"),
        "{injected:?}"
    );
    assert!(
        open.len() == 1 && open[0].contains("`permissions: {}`"),
        "{open:?}"
    );
    assert!(
        lax.len() == 1
            && lax[0].contains("do not run under `bash --noprofile --norc -euo pipefail {0}`"),
        "{lax:?}"
    );
}

#[test]
fn an_action_whose_script_runs_under_another_shell_is_found() {
    let lax = CARGO_TOOL.replacen(
        "      shell: bash --noprofile --norc -euo pipefail {0}\n",
        "      shell: bash\n",
        1,
    );

    let found = findings(".github/actions/cargo-tool/action.yml", &lax);

    assert_eq!(found.len(), 1);
    assert!(
        found[0]
            .message
            .contains("A script of the action does not run under")
    );
}
