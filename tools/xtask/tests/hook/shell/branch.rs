// SPDX-License-Identifier: Apache-2.0
//! The guard's reading of a push that names no branch, past what `shell.rs`
//! holds of it on `main` and on another branch: where git gives no branch,
//! on a detached head and where it does not answer.

use crate::fake::{Answer, exits};
use crate::{Machine, hook, typed};

/// A push that names no branch passes where git gives no branch.
///
/// Scenario: a checkout whose `origin` is this repository, and whose branch
/// git does not give, twice: on a detached head, for which git's
/// `symbolic-ref` exits 1 and prints nothing, and where git does not start
/// when it is asked the branch. On each, the five pushes that name no
/// branch: bare, with the remote alone, with `HEAD`, with `-u origin HEAD`,
/// and bare with its output sent to a file. What varies is the head and the
/// push.
///
/// Expected behavior:
/// - each of the five passes on each head: the guard prints nothing, so
///   none is read as a push to `main`;
/// - for each, git was asked the branch and nothing else: no remote's
///   address is read.
#[test]
fn a_push_that_names_no_branch_passes_where_git_gives_no_branch() {
    let heads = [
        ("a detached head", exits(1, "")),
        ("git does not start", Answer::Missing),
    ];
    let bare = [
        "git push",
        "git push origin",
        "git push origin HEAD",
        "git push -u origin HEAD",
        "git push > /dev/null 2>&1",
    ];
    for (head, answer) in heads {
        for command in bare {
            let machine = Machine::on_branch("")
                .answering("git symbolic-ref", answer.clone())
                .given(&typed(command));

            let printed = hook("shell", &machine);

            assert_eq!(printed, Vec::<String>::new(), "{head}: {command}");
            assert_eq!(
                machine.started(),
                ["git symbolic-ref --quiet --short HEAD"],
                "{head}: {command}"
            );
        }
    }
}
