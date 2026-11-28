// SPDX-License-Identifier: Apache-2.0
//! The guard before a shell command: each of its four refusals with its
//! whole reason, the forms of each as git and `gh` read them, the lines
//! beside them that pass, and a command aimed at another repository.

use crate::fake::exits;
use crate::{Machine, denied, hook, typed, typed_in};

/// What each refusal says its command does.
const FORCES: &str = "forces a push, which rewrites a branch that has been pushed";
const TO_MAIN: &str = "pushes to `main`";
const MERGES: &str = "merges a pull request by hand";
const APPROVES: &str = "approves a review";

/// What the guard answered to `command`, typed in the checkout's root on
/// the branch `wt/x`: the reason of its refusal, or `None` where it passed.
fn answered(machine: Machine, command: &str) -> Option<String> {
    let printed = hook("shell", &machine.given(&typed(command)));
    let line = printed.first()?;
    let reply: serde_json::Value = serde_json::from_str(line).unwrap_or_default();
    reply
        .pointer("/hookSpecificOutput/permissionDecisionReason")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

/// Which refusal `command` got on the branch `wt/x`, by what its reason
/// says the command does; `None` where it passed.
fn refused(command: &str) -> Option<&'static str> {
    let reason = answered(Machine::on_branch(""), command)?;
    [FORCES, TO_MAIN, MERGES, APPROVES]
        .into_iter()
        .find(|does| reason.contains(&format!("` {does}. ")))
}

/// Each of the four refusals gives the command, what it does, the page that
/// states the rule and the move.
///
/// Scenario: on the branch `wt/x`, four commands typed in the checkout: a
/// forced push, a push to `main`, a merge of a pull request with `gh`, and
/// an approving review.
///
/// Expected behavior:
/// - each is answered with one line, a refusal in Claude Code's shape for a
///   tool's call, whose reason is, whole: the command as typed, what it
///   does, the page of the tree and what it says, and the move.
#[test]
fn each_of_the_four_refusals_gives_the_command_what_it_does_the_page_and_the_move() {
    let cases = [
        (
            "git push --force origin wt/x",
            "`git push --force origin wt/x` forces a push, which rewrites a branch that has been pushed. `CONTRIBUTING.md`, in the fifth step of \"How a change is made\", says that such a branch is never rebased or force-pushed, so that every commit a read named is still there. Bring the branch up to date by a merge instead: `git fetch origin main`, `git merge origin/main`, `git push`.",
        ),
        (
            "git push origin main",
            "`git push origin main` pushes to `main`. `GOVERNANCE.md`, under \"The rule that guards `main`\", says that a change arrives by pull request. Put the work on a branch and open a pull request: `git switch -c <branch>`, `git push -u origin <branch>`, `gh pr create --draft --body-file <file>`.",
        ),
        (
            "gh pr merge 12 --squash",
            "`gh pr merge 12 --squash` merges a pull request by hand. The root hub, `AGENTS.md`, says that a change reaches `main` by `cargo xtask land`, which merges what its record names, green and up to date. Run `cargo xtask land <n> --message <file> --check` from a clean checkout of `main`, then without `--check`.",
        ),
        (
            "gh pr review 12 --approve",
            "`gh pr review 12 --approve` approves a review. `GOVERNANCE.md`, under \"Who merges\", says that an agent approves no review. Post the record as a comment instead: `gh pr comment <n> --body-file <file>`; `answering.md` of the skill `reviewing` gives its form.",
        ),
    ];
    for (command, reason) in cases {
        let machine = Machine::on_branch("").given(&typed(command));

        assert_eq!(hook("shell", &machine), [denied(reason)], "{command}");
    }
}

/// Each refusal is read as git and `gh` read the command, whatever its form.
///
/// Scenario: on the branch `wt/x`, the forms of each refused command: a
/// short option alone and in a cluster, an option with a value joined to
/// it, a refspec, git's own options before `push`, a variable or a folder
/// before the program, a second command of a line, the API's merge and
/// review by `gh api`, and a query that names them. What varies is the
/// command.
///
/// Expected behavior:
/// - each form of a forced push is refused as one;
/// - each push whose refspec's target is `main` is refused as a push to
///   `main`, and a forced one as forced, the first row that reads it;
/// - each form of a merge is refused as a merge;
/// - each form of an approving review is refused as one.
#[test]
fn each_refusal_is_read_as_git_and_gh_read_the_command_whatever_its_form() {
    let forms = [
        (FORCES, "git push -f"),
        (FORCES, "git push -fu origin wt/x"),
        (FORCES, "git push --force-with-lease=wt/x origin wt/x"),
        (FORCES, "git push --force-if-includes origin wt/x"),
        (FORCES, "git push --mirror"),
        (FORCES, "git push origin +wt/x"),
        (FORCES, "git push origin +main"),
        (FORCES, "git -C . -c push.default=current push --force"),
        (FORCES, "GIT_TRACE=1 /usr/bin/git push --force"),
        (FORCES, "git fetch origin && git push --force"),
        (FORCES, "cd tools && git push --force"),
        (TO_MAIN, "git push origin HEAD:main"),
        (TO_MAIN, "git push origin wt/x:refs/heads/main"),
        (TO_MAIN, "git push origin :main"),
        (TO_MAIN, "git push --delete origin main"),
        (TO_MAIN, "git push -u origin main"),
        (
            TO_MAIN,
            "git push https://github.com/reveal-hub/munus.git main",
        ),
        (MERGES, "gh pr merge"),
        (
            MERGES,
            "gh pr merge 12 --auto --squash --body 'the message'",
        ),
        (MERGES, "gh pr merge 12 --repo reveal-hub/munus"),
        (
            MERGES,
            "gh api -X PUT repos/reveal-hub/munus/pulls/12/merge",
        ),
        (
            MERGES,
            "gh api --method=put /repos/{owner}/{repo}/pulls/12/merge",
        ),
        (
            MERGES,
            "gh api -XPUT repos/:owner/:repo/pulls/12/merge -f merge_method=squash",
        ),
        (
            MERGES,
            "gh api graphql -f query='mutation { mergePullRequest(input: {pullRequestId: \"x\"}) { clientMutationId } }'",
        ),
        (APPROVES, "gh pr review -a 12"),
        (APPROVES, "gh pr review 12 -ab 'read'"),
        (
            APPROVES,
            "gh api repos/reveal-hub/munus/pulls/12/reviews -f event=APPROVE",
        ),
        (
            APPROVES,
            "gh api -XPOST repos/{owner}/{repo}/pulls/12/reviews -fevent=APPROVE",
        ),
        (
            APPROVES,
            "gh api graphql -f query='mutation { addPullRequestReview(input: {event: APPROVE}) { clientMutationId } }'",
        ),
    ];
    for (does, command) in forms {
        assert_eq!(refused(command), Some(does), "{command}");
    }
}

/// Beside each refusal, the lines that differ by a word pass, and so does
/// every way of skipping git's hooks.
///
/// Scenario: on the branch `wt/x`, commands that hold a refused word and
/// are no refused command: a dry run, a deletion of another branch, a
/// message that names a forced push to `main`, a branch whose name opens
/// with `main`, the workflow started on `main`, the landing command, a
/// merge of `main` into the branch, a comment and a request for changes, a
/// merge that waits turned off, a read of the API's merge, the smoke test's
/// script, a plain push, a command inside quotes, backticks or a
/// substitution, a quote that never closes; and a commit and a push that
/// skip git's hooks, which the guard does not refuse.
///
/// Expected behavior:
/// - each passes: the guard prints nothing.
#[test]
fn beside_each_refusal_the_lines_that_differ_by_a_word_pass() {
    let passing = [
        "git push -n origin wt/x",
        "git push --delete origin wt/x",
        "git push -d origin smoke/lint-1",
        "git commit -m 'refuse a forced push --force to main'",
        "git commit -F - <<'EOF'\nfix: no `git push --force origin main`\nEOF",
        "git push origin main-fix",
        "git push origin main:wt/x",
        "git push origin tag v0.1.0",
        "git push -o ci.skip origin wt/x",
        "git push",
        "git push -u origin wt/x",
        "git push origin HEAD",
        "git push --tags",
        "gh workflow run ci.yml --ref main",
        "cargo xtask land 12 --message /m/message.txt",
        "git merge origin/main",
        "git switch main && git pull --ff-only",
        "gh pr ready 12",
        "gh pr comment 12 --body-file /m/record.md",
        "gh pr review 12 --comment -b 'approve later, with --approve'",
        "gh pr review 12 --request-changes --body-file /m/read.md",
        "gh pr merge 12 --disable-auto",
        "gh pr create --draft --base main --title 'a title' --body-file /m/body.md",
        "gh api repos/reveal-hub/munus/pulls/12/merge",
        "gh api -X POST repos/reveal-hub/munus/git/refs -f ref=refs/tags/v0.0.0-check -f sha=abc",
        "gh api repos/reveal-hub/munus/pulls/12/reviews -f event=COMMENT -f body=APPROVE",
        ".github/ci-smoke.sh main",
        "echo 'git push --force' && echo \"gh pr merge 12\"",
        "echo `git push --force` $(gh pr merge 12)",
        "sh -c 'git push --force'",
        "gh pr edit 3 --title 'a commit's title' && git push --force",
        "git commit --no-verify -m 'a message'",
        "git commit -an -m 'a message'",
        "git push --no-verify origin wt/x",
        "git -c core.hooksPath=/dev/null commit -m 'a message'",
    ];
    for command in passing {
        assert_eq!(refused(command), None, "{command}");
        let machine = Machine::on_branch("").given(&typed(command));
        assert_eq!(hook("shell", &machine), Vec::<String>::new(), "{command}");
    }
}

/// A push that names no branch is refused while `main` is checked out, and
/// passes on another branch.
///
/// Scenario: the checkout on `main`, as git's `symbolic-ref` says, and four
/// pushes that name no branch: bare, with the remote alone, with `HEAD`,
/// and with `-u origin HEAD`; beside them a push of the tags alone and a
/// push of another branch by name. The same four on the branch `wt/x`.
///
/// Expected behavior:
/// - on `main`, each of the four is refused as a push to `main`, and the
///   branch was read from git in the checkout;
/// - on `main`, the push of the tags and the push of `wt/x` pass;
/// - on `wt/x`, each of the four passes.
#[test]
fn a_push_that_names_no_branch_is_refused_while_main_is_checked_out() {
    let on_main = || Machine::on_branch("").answering("git symbolic-ref", exits(0, "main\n"));
    let bare = [
        "git push",
        "git push origin",
        "git push origin HEAD",
        "git push -u origin HEAD",
    ];
    for command in bare {
        let reason = answered(on_main(), command).unwrap_or_default();
        assert!(
            reason.contains(&format!("` {TO_MAIN}. ")),
            "{command}: {reason}"
        );
        assert_eq!(refused(command), None, "{command}");
    }
    for command in ["git push --tags", "git push origin wt/x"] {
        assert_eq!(answered(on_main(), command), None, "{command}");
    }
    let machine = on_main().given(&typed("git push"));
    hook("shell", &machine);
    assert_eq!(
        machine.started(),
        [
            "git symbolic-ref --quiet --short HEAD",
            "git remote get-url --push origin"
        ]
    );
}

/// A command aimed at another repository passes.
///
/// Scenario: on the branch `wt/x`, refused commands aimed elsewhere: a push,
/// a merge and an approval typed in a folder outside the checkout; the same
/// after a `cd` that leaves it, and after one to a folder that a variable
/// names; with `git -C` and `--git-dir` to
/// another place; a merge and an approval with `--repo`, `GH_REPO` and an
/// endpoint of another repository; and a push to `main` of a remote whose
/// address is a fork's, by its name and as `origin`.
///
/// Expected behavior:
/// - each passes: the guard prints nothing;
/// - the same push to `main` of a remote that is this repository is
///   refused, and so is a forced push to the fork, which is refused
///   whatever the remote.
#[test]
fn a_command_aimed_at_another_repository_passes() {
    let fork = || {
        Machine::on_branch("").answering(
            "git remote get-url",
            exits(0, "https://github.com/someone/munus.git\n"),
        )
    };
    for command in [
        "git push --force",
        "gh pr merge 12",
        "gh pr review 12 --approve",
    ] {
        let outside = Machine::on_branch("").given(&typed_in(command, "/elsewhere/clone"));
        assert_eq!(hook("shell", &outside), Vec::<String>::new(), "{command}");
    }
    let elsewhere = [
        "cd /elsewhere/clone && git push --force",
        "cd \"$CLONE\" && git push --force",
        "cd .. && git push --force",
        "cd /elsewhere/clone && gh pr merge 12",
        "cd \"$CLONE\"; gh pr review 12 --approve",
        "git -C /elsewhere/clone push --force",
        "git -C ../other push origin main",
        "git --git-dir=/elsewhere/clone/.git push --force",
        "gh pr merge 12 --repo someone/other",
        "gh pr merge 12 -R github.com/someone/munus",
        "GH_REPO=someone/other gh pr review 12 --approve",
        "gh api -X PUT repos/someone/other/pulls/12/merge",
        "git push https://github.com/someone/munus.git main",
    ];
    for command in elsewhere {
        assert_eq!(refused(command), None, "{command}");
    }
    for command in ["git push fork main", "git push origin main"] {
        assert_eq!(answered(fork(), command), None, "{command}");
    }

    assert_eq!(refused("git push upstream main"), Some(TO_MAIN));
    let forced = answered(fork(), "git push --force fork wt/x").unwrap_or_default();
    assert!(forced.contains(&format!("` {FORCES}. ")), "{forced}");
}
