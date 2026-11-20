// SPDX-License-Identifier: Apache-2.0
//! The shape of a workflow that does not hold the required check: the rules
//! that bind the workflow of `ci-ok`, or a job that fetches the tool `plan`
//! uploads, do not bind it, and what they protect is still found in it.

use xtask::ci::shape::{across, findings};

use super::shape::{CI, PATH, holds, planted};

/// A second workflow, started by hand only, whose named jobs pass an artefact
/// of its own between them, by its name: none of the rules that bind the
/// workflow of the required check, or the tool `plan` uploads, holds it.
const RELEASE: &str = "\
name: release
on:
  workflow_dispatch:
permissions: {}
defaults:
  run:
    shell: bash --noprofile --norc -euo pipefail {0}
jobs:
  build:
    name: Build the archives
    runs-on: ubuntu-24.04
    timeout-minutes: 30
    permissions:
      contents: read
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - run: make dist
      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        with:
          name: dist
          path: dist/
  publish:
    name: Publish the archives
    needs: build
    runs-on: ubuntu-24.04
    timeout-minutes: 10
    permissions:
      contents: read
    steps:
      - name: Fetch the archives
        uses: actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333 # v8.0.2
        with:
          name: dist
          path: ${{ runner.temp }}/dist
      - name: Publish them
        env:
          GH_TOKEN: ${{ github.token }}
        run: ./publish \"$RUNNER_TEMP/dist\"
";

const RELEASE_PATH: &str = ".github/workflows/release.yml";

/// The messages of the findings of the second workflow with `old` replaced
/// by `new`, once.
fn released(old: &str, new: &str) -> Vec<String> {
    assert_eq!(RELEASE.matches(old).count(), 1, "{old}");
    findings(RELEASE_PATH, &RELEASE.replacen(old, new, 1))
        .into_iter()
        .map(|finding| finding.message)
        .collect()
}

/// A workflow that does not hold the required check may name its jobs and pass
/// its own artefacts between them.
///
/// Scenario: a second workflow, started by hand, whose two named jobs pass an
/// artefact of their own, not the tool, by its name; beside the repository's
/// workflow as committed; and the second workflow also started on a push to
/// `main`.
///
/// Expected behavior:
/// - the second workflow gives no finding;
/// - the two workflows together give no finding;
/// - the second workflow started on a push to `main` gives no finding.
#[test]
fn a_workflow_without_the_required_check_may_name_its_jobs_and_pass_its_own_artefacts() {
    assert_eq!(findings(RELEASE_PATH, RELEASE), Vec::new());
    assert_eq!(
        across(&[
            (PATH.to_owned(), CI.to_owned()),
            (RELEASE_PATH.to_owned(), RELEASE.to_owned()),
        ]),
        Vec::new()
    );
    let pushed = released(
        "on:\n  workflow_dispatch:\n",
        "on:\n  push:\n    branches: [main]\n  workflow_dispatch:\n",
    );
    assert_eq!(pushed, Vec::<String>::new());
}

/// A job of another workflow named as the required check is found, and in the
/// workflow of `ci-ok` any name is.
///
/// Scenario: the second workflow with its job `publish` named `ci-ok`, and in
/// another copy named by an expression; and the repository's workflow with its
/// job `rules` given a name.
///
/// Expected behavior:
/// - each copy of the second workflow gives one finding, that the job `publish`
///   is named so that GitHub can report it as the required check `ci-ok`;
/// - the repository's workflow gives one finding, that the job `rules` states a
///   `name`.
#[test]
fn a_job_of_another_workflow_named_as_the_required_check_is_found() {
    let plain = released("    name: Publish the archives\n", "    name: ci-ok\n");
    let expressed = released(
        "    name: Publish the archives\n",
        "    name: ${{ inputs.check }}\n",
    );
    let named_in_ci = planted(
        "  rules:\n    needs: plan\n",
        "  rules:\n    name: Rules\n    needs: plan\n",
    );

    for found in [&plain, &expressed] {
        assert!(
            found.len() == 1
                && holds(found, "The job `publish` is named `")
                && holds(
                    found,
                    "which GitHub can report as the required check `ci-ok`"
                ),
            "{found:?}"
        );
    }
    assert!(
        named_in_ci.len() == 1 && holds(&named_in_ci, "The job `rules` states a `name`"),
        "{named_in_ci:?}"
    );
}

/// Another workflow that fetches the tool by its name, or every artefact of a
/// run, is found.
///
/// Scenario: the second workflow, whose job `publish` fetches, from another
/// run, the artefact named `xtask` in one copy, and every artefact of that run
/// in another.
///
/// Expected behavior:
/// - each copy gives a finding that the job `publish` fetches the run's
///   artefacts by name.
#[test]
fn another_workflow_that_fetches_the_tool_by_name_is_found() {
    let by_name = released(
        "        with:\n          name: dist\n          path: ${{ runner.temp }}/dist\n",
        "        with:\n          name: xtask\n          run-id: ${{ inputs.run }}\n          github-token: ${{ github.token }}\n          path: ${{ runner.temp }}/dist\n",
    );
    let every = released(
        "        with:\n          name: dist\n          path: ${{ runner.temp }}/dist\n",
        "        with:\n          run-id: ${{ inputs.run }}\n          github-token: ${{ github.token }}\n          path: ${{ runner.temp }}/dist\n",
    );

    for found in [&by_name, &every] {
        assert!(
            holds(
                found,
                "The job `publish` fetches the run's artefacts by name"
            ),
            "{found:?}"
        );
    }
}
