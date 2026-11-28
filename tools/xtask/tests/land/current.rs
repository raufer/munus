// SPDX-License-Identifier: Apache-2.0
//! Checks 6 and 7: the head is not behind `main`, and no review thread is
//! open.
//!
//! How far a head is behind is the number the call printed for real heads.
//! The threads are made by hand in the shape GitHub's GraphQL interface
//! gives them: no pull request of the repository held a thread to record,
//! so only the answer with none is a recorded one.

use xtask::finding::Exit;

use crate::fake::{exits, run};
use crate::{HEAD, LAND, key, landable, refusal};

/// Returns what the call of [`key::THREADS`] prints for these threads, each
/// whether it is resolved, its file and its line.
fn threads(listed: &[(bool, &str, Option<u32>)]) -> String {
    let nodes: Vec<String> = listed
        .iter()
        .map(|(resolved, path, line)| {
            let line = line.map_or_else(|| "null".to_owned(), |line| line.to_string());
            format!("{{\"isResolved\":{resolved},\"path\":\"{path}\",\"line\":{line}}}")
        })
        .collect();
    format!(
        "{{\"data\":{{\"repository\":{{\"pullRequest\":{{\"reviewThreads\":{{\"totalCount\":{},\"nodes\":[{}]}}}}}}}}}}",
        listed.len(),
        nodes.join(",")
    )
}

/// A head that is behind `main`, by one commit or by more, is refused, with how far and the move that merges `main` into it.
///
/// Scenario: the machine on which the pull request merges, but GitHub's
/// comparison of `main` with its head says the head lacks commits of `main`.
/// What varies is how many: one, two and fifteen.
///
/// Expected behavior:
/// - each exits 1 with one finding at `CONTRIBUTING.md` that says by how
///   many commits the head is behind `main`, with the move: merge `main`
///   into the branch, never a rebase;
/// - none is merged.
#[test]
fn a_head_behind_main_by_one_commit_or_more_is_refused_with_how_far_and_the_move() {
    for behind in [1, 2, 15] {
        let fake = landable().answering(key::BEHIND, exits(0, &format!("{behind}\n")));

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings, "{behind}");
        assert_eq!(
            run.out,
            [refusal(
                "CONTRIBUTING.md:1",
                &format!(
                    "The head `{HEAD}` of the pull request #12 is behind `main` by {behind} commit(s)."
                ),
                "Merge `main` into the branch, never a rebase, and push; what moved is read before a record names the head it then has."
            )]
        );
        assert!(!fake.ran(key::MERGE), "{behind}");
    }
}

/// Each open review thread is a finding at the thread's own place.
///
/// Scenario: the machine on which the pull request merges, but the pull
/// request holds three review threads: one resolved, one open on line 40 of
/// a file of the tool, and one open on a page with no line.
///
/// Expected behavior:
/// - `land` exits 1;
/// - it prints one finding for each open thread, at the thread's file and
///   line, and at line 1 where it has none, each with the move: answer it,
///   and have whoever accepts the change resolve it;
/// - nothing is merged.
#[test]
fn each_open_review_thread_is_a_finding_at_its_own_place() {
    let listed = threads(&[
        (true, "docs/kit.md", Some(12)),
        (false, "tools/xtask/src/stage.rs", Some(40)),
        (false, "docs/kit.md", None),
    ]);
    let fake = landable().answering(key::THREADS, exits(0, &listed));

    let run = run(LAND, &fake);

    let the_move = "Answer it in the thread, and have whoever accepts the change resolve it.";
    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            refusal(
                "tools/xtask/src/stage.rs:40",
                "A review thread of the pull request #12 is open here.",
                the_move
            ),
            refusal(
                "docs/kit.md:1",
                "A review thread of the pull request #12 is open here.",
                the_move
            ),
        ]
    );
    assert!(!fake.ran(key::MERGE));
}

/// A pull request whose review threads are all resolved merges.
///
/// Scenario: the machine on which the pull request merges, whose pull
/// request holds two review threads, both resolved.
///
/// Expected behavior:
/// - `land` exits 0;
/// - it asks GitHub for the merge.
#[test]
fn a_pull_request_whose_review_threads_are_all_resolved_merges() {
    let listed = threads(&[
        (true, "docs/kit.md", Some(12)),
        (true, "tools/xtask/src/stage.rs", Some(40)),
    ]);
    let fake = landable().answering(key::THREADS, exits(0, &listed));

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(fake.ran(key::MERGE));
}
