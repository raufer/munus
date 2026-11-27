// SPDX-License-Identifier: Apache-2.0
//! Check 0: `land` runs only as the code of `main`, from a checkout that
//! holds nothing else.

use xtask::finding::Exit;

use crate::fake::{exits, run};
use crate::{LAND, MAIN, git, key, landable, refusal};

/// The move that clears either refusal of the checkout.
const MOVE: &str = "Run it from a clean checkout of `main`: `git switch main`, then `git pull --ff-only`; keep the merge's message in a file outside the checkout.";

/// A checkout that is not at the commit of `main` is refused before the pull request is read.
///
/// Scenario: the machine on which the pull request merges, but its checkout
/// is at another commit than the one GitHub gives for `main`, as a change's
/// branch is.
///
/// Expected behavior:
/// - `land` exits 1;
/// - it prints one finding, at the root hub, that names both commits and
///   says that the `land` that runs is not the code of `main`, with the
///   move;
/// - the pull request is never read, and nothing is merged.
#[test]
fn a_checkout_that_is_not_at_the_commit_of_main_is_refused_before_the_pull_request_is_read() {
    let other = "9999999999999999999999999999999999999999";
    let fake = landable().answering("git rev-parse HEAD", exits(0, &format!("{other}\n")));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [refusal(
            "AGENTS.md:1",
            &format!(
                "The checkout is at `{other}`, and `main` is at `{MAIN}` on GitHub, so the `land` that runs here is not the code of `main`."
            ),
            MOVE
        )]
    );
    assert!(!fake.ran(key::VIEW));
    assert!(!fake.ran(key::MERGE));
}

/// A checkout that holds a path that differs from its commit is refused, an untracked file among them.
///
/// Scenario: the machine on which the pull request merges, at the commit of
/// `main`, but git reports two paths of the checkout: a changed file of the
/// tool, and an untracked file.
///
/// Expected behavior:
/// - `land` exits 1;
/// - it prints one finding, at the root hub, that counts the two paths and
///   names the first, with the move;
/// - nothing is merged.
#[test]
fn a_checkout_that_holds_a_path_that_differs_from_its_commit_is_refused() {
    let fake = landable().answering(
        "git status --porcelain",
        exits(0, " M tools/xtask/src/lib.rs\n?? message.txt\n"),
    );

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [refusal(
            "AGENTS.md:1",
            "The checkout holds 2 path(s) that differ from its commit, `M tools/xtask/src/lib.rs` first, so the `land` that runs here is not the code of `main`.",
            MOVE
        )]
    );
    assert!(!fake.ran(key::MERGE));
}

/// The commit of `main` is GitHub's answer, and git is asked only for the checkout's commit and state.
///
/// Scenario: the machine on which the pull request merges; its checkout's
/// own remote-tracking branch, were it asked, would name another commit
/// than GitHub does.
///
/// Expected behavior:
/// - `land` exits 0, having merged;
/// - the only two starts of git are `git rev-parse HEAD` and
///   `git status --porcelain`: nothing is fetched, and no branch, log or
///   difference of the checkout is read.
#[test]
fn the_commit_of_main_is_github_s_and_git_is_asked_only_for_the_checkout_s_commit_and_state() {
    let fake = landable().answering(
        "origin/main",
        exits(0, "9999999999999999999999999999999999999999\n"),
    );

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(git(&fake), ["git rev-parse HEAD", "git status --porcelain"]);
}
