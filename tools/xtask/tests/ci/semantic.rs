// SPDX-License-Identifier: Apache-2.0
//! The semantic tier's workflow, `.github/workflows/semantic.yml`: as
//! committed it holds its shape and reaches perch's key at the one place
//! `SECRETS` states; and each way of widening what reaches the key, or what
//! perch is asked, planted in a copy, is a finding of the shape or of the
//! release's stage.

use xtask::ci::shape::findings;
use xtask::ci::shape::semantic::WORKFLOW;
use xtask::release::workflows::publish_only_in_the_release;

/// The workflow, as committed.
const SEMANTIC: &str = include_str!("../../../../.github/workflows/semantic.yml");

/// The line of the step that asks perch which names the API's endpoint.
const ENDPOINT: &str = "          PERCH_BASE_URL: https://api.typesafe.ai/v1/systemone\n";

/// The same line naming another endpoint.
const ELSEWHERE: &str = "          PERCH_BASE_URL: https://elsewhere.invalid/\n";

/// The messages of the shape's and the release stage's findings of the
/// workflow with `old` replaced by `new`, once.
fn planted(old: &str, new: &str) -> Vec<String> {
    assert_eq!(SEMANTIC.matches(old).count(), 1, "{old}");
    let text = SEMANTIC.replacen(old, new, 1);
    findings(WORKFLOW, &text)
        .into_iter()
        .chain(publish_only_in_the_release(&[(WORKFLOW.to_owned(), text)]))
        .map(|finding| finding.message)
        .collect()
}

/// The semantic tier's workflow holds its shape and reaches its key where `SECRETS` states.
///
/// Scenario: `.github/workflows/semantic.yml` as committed.
///
/// Expected behavior:
/// - the shape gives no finding;
/// - the release's stage, which holds every workflow's grants and secrets,
///   gives no finding.
#[test]
fn the_semantic_tier_s_workflow_holds_its_shape_and_reaches_its_key_where_stated() {
    assert_eq!(findings(WORKFLOW, SEMANTIC), Vec::new());
    assert_eq!(
        publish_only_in_the_release(&[(WORKFLOW.to_owned(), SEMANTIC.to_owned())]),
        Vec::new()
    );
}

/// Each way of widening what reaches perch's key, or what perch is asked, is found.
///
/// Scenario: the committed workflow with one change at a time: another
/// event beside `pull_request`, `workflow_run` or `pull_request_target`; the
/// job's condition without the fork's test or without Dependabot's; a grant
/// to write to pull requests; an `env` on the job; the API's endpoint in the
/// step that asks changed to another, or taken out, so that perch would read
/// the key as a sign-in to its own cloud; the ask let through with
/// `|| true`, or asked again with `--force`; perch fetched by `npx` at no
/// pin; a step beside the held ones that runs perch; a second job; the
/// workflow's `env:` widened; and the key given to the step that writes the
/// summary. What varies is the change.
///
/// Expected behavior:
/// - each change gives a finding whose message holds the words beside it in
///   the table.
#[test]
fn each_way_of_widening_what_reaches_the_key_or_what_perch_is_asked_is_found() {
    let ask = "        run: cargo xtask semantic --base \"$BASE\" --format github | tee \"$RUNNER_TEMP/semantic\"\n";
    let cases = [
        (
            "on:\n  pull_request:\n",
            "on:\n  workflow_run:\n    workflows: [ci]\n  pull_request:\n",
            "runs on another event than `pull_request`",
        ),
        (
            "  pull_request:\n    types",
            "  pull_request_target:\n    types",
            "runs on another event than `pull_request`",
        ),
        (
            "github.event.pull_request.head.repo.full_name == github.repository && ",
            "",
            "runs on another condition",
        ),
        (
            " && github.event.pull_request.user.login != 'dependabot[bot]'",
            "",
            "runs on another condition",
        ),
        (
            "      contents: read\n    steps:",
            "      contents: read\n      pull-requests: write\n    steps:",
            "is granted more than `contents: read`",
        ),
        (
            "  semantic:\n    if:",
            "  semantic:\n    env:\n      PERCH_BASE_URL: https://elsewhere.invalid/\n    if:",
            "states `env`",
        ),
        (ENDPOINT, ELSEWHERE, "gives its script another `env:`"),
        (ENDPOINT, "", "gives its script another `env:`"),
        (
            ask,
            &ask.replace(" | tee", " || true | tee"),
            "runs another script",
        ),
        (
            ask,
            &ask.replace("--format github", "--format github --force"),
            "runs another script",
        ),
        (
            "        run: pnpm --dir .perch install --frozen-lockfile --ignore-scripts\n",
            "        run: npx --yes @lakeday/perch@latest --version\n",
            "runs another script",
        ),
        (
            "      - name: Say what to read\n",
            "      - name: Also\n        run: npx --yes @lakeday/perch scan\n\n      - name: Say what to read\n",
            "names perch or the tier's command",
        ),
        (
            "jobs:\n",
            "jobs:\n  other:\n    runs-on: ubuntu-24.04\n    timeout-minutes: 5\n    permissions:\n      contents: read\n    steps:\n      - run: \"true\"\n",
            "holds the job `other` beside",
        ),
        (
            "  CARGO_INCREMENTAL: \"0\"\n",
            "  CARGO_INCREMENTAL: \"0\"\n  PERCH_BASE_URL: https://elsewhere.invalid/\n",
            "gives every step an `env:` other",
        ),
        (
            "          ASKED: ${{ steps.ask.outcome }}\n",
            "          ASKED: ${{ steps.ask.outcome }}\n          KEY: ${{ secrets.PERCH_API_KEY }}\n",
            "reaches the context `secrets`",
        ),
    ];
    for (old, new, words) in cases {
        let found = planted(old, new);
        assert!(
            found.iter().any(|message| message.contains(words)),
            "{words}: {found:?}"
        );
    }
}
