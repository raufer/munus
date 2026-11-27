// SPDX-License-Identifier: Apache-2.0
//! The order of the checks: the first that fails is the refusal, and the
//! next is reached only once it is mended.

use xtask::finding::Exit;

use crate::fake::{Fake, exits, run};
use crate::{HEAD, LAND, MESSAGE, Viewed, key, landable, record};

/// The words by which each check's refusal is known, in the order `land`
/// makes the checks: the checkout, an open pull request, whose it is, a
/// draft, the signers, the record, `ci-ok`, behind `main`, a review thread,
/// the message.
const SAID: [&str; 10] = [
    "The checkout is at",
    "is `MERGED`, and only an open one merges",
    "is from `stranger`",
    "is a draft",
    "changes the release's signers",
    "No record of acceptance names the head",
    "`ci-ok` is red on the head",
    "is behind `main` by 2 commit(s)",
    "A review thread of the pull request #12 is open here",
    "ends with no `Co-Authored-By` line",
];

/// Returns the machine on which the pull request merges, with every check
/// from the `mended`th on made to fail.
fn failing_from(mended: usize) -> Fake {
    let broken = |check: usize| check >= mended;
    let viewed = Viewed {
        state: if broken(1) { "MERGED" } else { "OPEN" },
        login: if broken(2) { "stranger" } else { "owner" },
        draft: broken(3),
        comments: if broken(5) {
            Vec::new()
        } else {
            vec![record(HEAD)]
        },
        ..Viewed::default()
    };
    let mut fake = landable().answering(key::VIEW, viewed.printed());
    if broken(0) {
        fake = fake.answering(
            "git rev-parse HEAD",
            exits(0, "9999999999999999999999999999999999999999\n"),
        );
    }
    if broken(4) {
        fake = fake.answering(
            key::FILES,
            exits(
                0,
                "{\"filename\":\".github/allowed_signers\",\"previous_filename\":null}\n{\"filename\":\"docs/kit.md\",\"previous_filename\":null}\n",
            ),
        );
    }
    if broken(6) {
        fake = fake.answering(
            key::RUNS,
            exits(
                0,
                "{\"conclusion\":\"failure\",\"event\":\"pull_request\",\"id\":101,\"path\":\".github/workflows/ci.yml\",\"run_started_at\":\"2026-01-05T10:00:00Z\",\"status\":\"completed\"}\n",
            ),
        );
        fake = fake.answering(
            "actions/runs/101/jobs",
            exits(0, "{\"conclusion\":\"failure\",\"name\":\"ci-ok\"}\n"),
        );
    }
    if broken(7) {
        fake = fake.answering(key::BEHIND, exits(0, "2\n"));
    }
    if broken(8) {
        fake = fake.answering(
            key::THREADS,
            exits(
                0,
                "{\"data\":{\"repository\":{\"pullRequest\":{\"reviewThreads\":{\"totalCount\":1,\"nodes\":[{\"isResolved\":false,\"path\":\"docs/kit.md\",\"line\":3}]}}}}}",
            ),
        );
    }
    if broken(9) {
        fake = fake.with_file(MESSAGE.0, "A stage says why it did not run.\n");
    }
    fake
}

/// The first check that fails is the refusal, and each later check is reached only once those before it pass.
///
/// Scenario: a pull request that fails every check at once: the checkout is
/// not at the commit of `main`, the pull request is merged already, a
/// stranger opened it, it is a draft, it changes the release's signers, no
/// record names its head, `ci-ok` is red, it is behind `main`, a review
/// thread is open, and the merge's message ends with no attribution. The
/// checks are then mended one by one, in the order `land` makes them. What
/// varies is how many are mended.
///
/// Expected behavior:
/// - with none to nine checks mended, `land` exits 1 with one finding, that
///   of the first check not yet mended, and starts no merge;
/// - with all ten mended, `land` exits 0 and asks for the merge.
#[test]
fn the_first_check_that_fails_is_the_refusal_and_each_later_one_is_reached_once_those_before_pass()
{
    for (mended, said) in SAID.iter().enumerate() {
        let fake = failing_from(mended);

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings, "{said}");
        assert_eq!(run.out.len(), 1, "{said}: {:?}", run.out);
        assert!(
            run.out[0].starts_with("[land] ") && run.out[0].contains(said),
            "{said}: {}",
            run.out[0]
        );
        assert!(!fake.ran(key::MERGE), "{said}");
    }

    let fake = failing_from(SAID.len());

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(fake.ran(key::MERGE));
}
