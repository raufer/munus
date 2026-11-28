// SPDX-License-Identifier: Apache-2.0
//! The stop: the states in which it runs nothing, what it answers to
//! findings, to a failed tool and to the limit, what it remembers of a
//! tree, and the next step it says of a green one.
//!
//! What `verify` prints here is what it printed in real runs of
//! `cargo xtask verify --fast` on a branch of the tree: a finding of
//! Clippy's and one of the guides', and the line of a tool that is not on
//! the machine.

use crate::fake::{Answer, exits};
use crate::{BLOB, CHANGED, HEAD, Machine, Turn, blocked, hook, root, stopping, told};

/// The change of every case: one file of the wire.
const TRACKED: &str = "M\0crates/wire/src/lib.rs\0";

/// The key of the lints' command line.
const LINTS: &str = "cargo xtask verify --fast";

/// Two findings, as `verify` prints them, one a line.
const FINDINGS: &str = "[clippy::unwrap_used] crates/wire/src/lib.rs:12: Used `unwrap()` on a `Result` value. — fix: Return the failure to the caller.\n[GUIDE-002] tools/AGENTS.md:1: The hub holds 2,410 tokens, past the 2,400 of a language hub. — fix: Bring the hub within its allowance without dropping a rule.\n";

/// The line of a tool that is not on the machine, as `verify` prints it on
/// standard error after its notes.
const NO_UVX: &str = "note: `reuse` ran in 0.00 s, with 0 finding(s) and 1 failed tool(s).\ntool `uvx` failed: The program `uvx` was not found on `PATH`. — fix: Install `uv` 0.13.6, which brings `uvx`, and put it on `PATH`.\n";

/// A branch whose tree is clean and pushed, and whose lints pass.
fn pushed() -> Machine {
    Machine::on_branch(TRACKED)
        .given(&stopping(Turn::First))
        .answering("git status --porcelain", exits(0, ""))
        .answering("@{upstream}", exits(0, "origin/wt/x\n"))
        .answering("git rev-list --count", exits(0, "0\n"))
}

/// The tree's identity, as the stop remembers it, before what was said.
fn identity() -> String {
    format!(
        "checkout {}\nbase 0123456789ab\nhead {HEAD}\n{BLOB} {CHANGED}",
        root()
    )
}

/// In each state where the stop has nothing to judge, it says nothing and
/// the lints do not run.
///
/// Scenario: a branch with one changed file, and a stop in each of these
/// states: on `main`; on a detached head, where git names no branch; with a
/// merge under way, and with a rebase under way, as the files of git's own
/// folder show; with nothing changed against the base; on a tree it
/// remembers as judged; and while another stop holds the lock.
///
/// Expected behavior:
/// - in each, the stop prints nothing, and `cargo xtask verify` does not
///   start;
/// - nothing is written.
#[test]
fn in_each_state_where_the_stop_has_nothing_to_judge_it_says_nothing_and_runs_no_lint() {
    let changed = || Machine::on_branch(TRACKED).given(&stopping(Turn::First));
    let states = [
        (
            "on main",
            changed().answering("git symbolic-ref", exits(0, "main\n")),
        ),
        (
            "detached",
            changed().answering("git symbolic-ref", exits(1, "")),
        ),
        ("a merge", changed().with_file(".git/MERGE_HEAD", HEAD)),
        (
            "a rebase",
            changed().with_file(".git/rebase-merge/head-name", "refs/heads/wt/x\n"),
        ),
        (
            "nothing changed",
            Machine::on_branch("").given(&stopping(Turn::First)),
        ),
        (
            "already judged",
            changed().with_file(
                "target/xtask/hook/judged",
                &format!("{}\nsaid green\n", identity()),
            ),
        ),
        ("the lock is held", changed().held()),
    ];
    for (state, machine) in states {
        assert_eq!(hook("stop", &machine), Vec::<String>::new(), "{state}");
        assert!(!machine.fake.ran(LINTS), "{state}");
        assert_eq!(machine.written(), [], "{state}");
    }
}

/// A stop of a turn that a hook already continued ends it, and asks git
/// nothing.
///
/// Scenario: a branch with one changed file whose lints would give
/// findings, and a stop whose payload says that a hook already continued
/// the turn.
///
/// Expected behavior:
/// - the stop prints nothing;
/// - no program starts, git among them.
#[test]
fn a_stop_of_a_turn_that_a_hook_already_continued_ends_it_and_asks_git_nothing() {
    let machine = Machine::on_branch(TRACKED)
        .given(&stopping(Turn::Continued))
        .answering(LINTS, exits(1, FINDINGS));

    assert_eq!(hook("stop", &machine), Vec::<String>::new());
    assert_eq!(machine.started(), Vec::<String>::new());
}

/// Findings are one more round that carries each, and the same tree is not
/// judged again.
///
/// Scenario: a branch with one changed file, on which
/// `cargo xtask verify --fast` exits 1 with two findings; then a second
/// stop of a later turn on the same tree.
///
/// Expected behavior:
/// - the first stop prints one line that continues the turn, whose reason
///   is, whole: how many findings, what to do, and each finding on a line
///   of its own, as `verify` printed it;
/// - the lints were run to a deadline 90 seconds away, as
///   `cargo xtask verify --fast` and nothing more, with cargo's, uv's,
///   pnpm's and rustup's switches set so that nothing is downloaded;
/// - the tree's identity is written under the build folder, with `red 2`;
/// - the second stop prints nothing, and the lints ran once in all.
#[test]
fn findings_are_one_more_round_and_the_same_tree_is_not_judged_again() {
    let machine = Machine::on_branch(TRACKED)
        .given(&stopping(Turn::First))
        .answering(LINTS, exits(1, FINDINGS));

    let first = hook("stop", &machine);
    let second = hook("stop", &machine);

    assert_eq!(
        first,
        [blocked(&format!(
            "`cargo xtask verify --fast` found 2 finding(s) in what this branch changes. Mend each as its `fix:` says, then run `cargo xtask verify --fast` yourself: the next stop of this turn judges nothing.\n{}",
            FINDINGS.trim_end()
        ))]
    );
    assert_eq!(machine.bounded(), [(LINTS.to_owned(), 90)]);
    for (name, value) in [
        ("CARGO_NET_OFFLINE", "true"),
        ("UV_OFFLINE", "1"),
        ("npm_config_offline", "true"),
        ("RUSTUP_AUTO_INSTALL", "0"),
    ] {
        assert_eq!(
            machine.fake.found(LINTS, name),
            [Some(value.to_owned())],
            "{name}"
        );
    }
    assert_eq!(
        machine.written(),
        [(
            "target/xtask/hook/judged".to_owned(),
            format!("{}\nsaid red 2\n", identity())
        )]
    );
    assert_eq!(second, Vec::<String>::new());
    assert_eq!(machine.fake.lines(LINTS).len(), 1);
}

/// A round carries sixty findings at most, and says how to read the rest.
///
/// Scenario: a branch on which the lints exit 1 with seventy findings, and
/// with the line of a tool that failed beside them.
///
/// Expected behavior:
/// - the reason holds the opening line, which counts seventy, sixty
///   findings, then a line that says ten more are printed by the command,
///   then one line with the tool that failed;
/// - the tree is remembered with `red 70`.
#[test]
fn a_round_carries_sixty_findings_at_most_and_says_how_to_read_the_rest() {
    let many = (1..=70)
        .map(|line| format!("[rustc] crates/wire/src/lib.rs:{line}: A fault. — fix: Mend it.\n"))
        .collect::<Vec<_>>()
        .concat();
    let machine = Machine::on_branch(TRACKED)
        .given(&stopping(Turn::First))
        .answering(LINTS, Answer::Exits(1, many, NO_UVX.to_owned()));

    let printed = hook("stop", &machine);

    let reply: serde_json::Value =
        serde_json::from_str(printed.first().map_or("", String::as_str)).unwrap_or_default();
    let reason: Vec<&str> = reply["reason"]
        .as_str()
        .unwrap_or_default()
        .lines()
        .collect();
    assert_eq!(reason.len(), 63);
    assert!(reason[0].starts_with("`cargo xtask verify --fast` found 70 finding(s)"));
    assert_eq!(
        reason[60],
        "[rustc] crates/wire/src/lib.rs:60: A fault. — fix: Mend it."
    );
    assert_eq!(
        reason[61],
        "and 10 more: `cargo xtask verify --fast` prints them all."
    );
    assert_eq!(
        reason[62],
        "1 tool(s) failed as well, so a stage did not run: tool `uvx` failed: The program `uvx` was not found on `PATH`. — fix: Install `uv` 0.13.6, which brings `uvx`, and put it on `PATH`."
    );
    assert_eq!(
        machine
            .written()
            .first()
            .map(|(_, text)| text.ends_with("\nsaid red 70\n")),
        Some(true)
    );
}

/// A failed tool and a `cargo` that is missing are a line for the person,
/// and the tree is not remembered.
///
/// Scenario: three branches with one changed file: on the first the lints
/// exit 2 with the line of a tool that is not on the machine; on the
/// second `cargo xtask` exits 101 with the compiler's last line, as when
/// the tool itself does not build; on the third no `cargo` is on `PATH`.
///
/// Expected behavior:
/// - the first prints one line for the person, whole: the tool's own line,
///   and that it is no finding of the change;
/// - the second prints one with what cargo last said;
/// - the third prints one that says `cargo` is not on `PATH`;
/// - none continues the turn, and nothing is written.
#[test]
fn a_failed_tool_is_a_line_for_the_person_and_the_tree_is_not_remembered() {
    let stop = |answer| {
        Machine::on_branch(TRACKED)
            .given(&stopping(Turn::First))
            .answering(LINTS, answer)
    };
    let cases = [
        (
            stop(Answer::Exits(2, String::new(), NO_UVX.to_owned())),
            "munus: the stop's `cargo xtask verify --fast` could not judge this tree: tool `uvx` failed: The program `uvx` was not found on `PATH`. — fix: Install `uv` 0.13.6, which brings `uvx`, and put it on `PATH`. It is no finding of the change.",
        ),
        (
            stop(Answer::Exits(
                101,
                String::new(),
                "error: could not compile `xtask` (lib) due to 1 previous error\n".to_owned(),
            )),
            "munus: the stop's `cargo xtask verify --fast` could not judge this tree: error: could not compile `xtask` (lib) due to 1 previous error It is no finding of the change.",
        ),
        (
            stop(Answer::Missing),
            "munus: the stop's `cargo xtask verify --fast` could not start, since the program `cargo` is not on `PATH`, so this tree was not judged.",
        ),
    ];
    for (machine, line) in cases {
        assert_eq!(hook("stop", &machine), [told(line)]);
        assert_eq!(machine.written(), []);
    }
}

/// Lints that pass their limit are a line for the person, and the tree is
/// not remembered.
///
/// Scenario: a branch with one changed file on which
/// `cargo xtask verify --fast` takes 120 seconds, past the limit of 90.
///
/// Expected behavior:
/// - the stop prints one line for the person, whole: the limit, that the
///   program was stopped with every program it started, that the tree was
///   not judged, and the command to run;
/// - the turn is not continued, and nothing is written, so that the next
///   stop judges the tree.
#[test]
fn lints_that_pass_their_limit_are_a_line_for_the_person_and_the_tree_is_not_remembered() {
    let machine = Machine::on_branch(TRACKED)
        .given(&stopping(Turn::First))
        .taking(LINTS, 120);

    assert_eq!(
        hook("stop", &machine),
        [told(
            "munus: the stop's `cargo xtask verify --fast` passed its limit of 90 seconds and was stopped with every program it started, so this tree was not judged. Run `cargo xtask verify --fast` yourself."
        )]
    );
    assert_eq!(machine.bounded(), [(LINTS.to_owned(), 90)]);
    assert_eq!(machine.written(), []);
}

/// A green tree is told its next step once, from git alone.
///
/// Scenario: four branches whose lints pass: one whose tree holds work
/// that no commit holds; one clean, with two commits that its upstream
/// does not hold; one clean with no upstream; and one clean and pushed.
///
/// Expected behavior:
/// - the first continues the turn with the words on a commit, whole, and
///   remembers `commit`;
/// - the second, with the words on landing, which count the two commits,
///   and remembers `land`;
/// - the third, with the same words, which say that the branch has no
///   upstream;
/// - the fourth prints nothing, and remembers `green`;
/// - the pushed branch's stop started these programs and no other: git,
///   asked, and the lints.
#[test]
fn a_green_tree_is_told_its_next_step_once_from_git_alone() {
    let green = || Machine::on_branch(TRACKED).given(&stopping(Turn::First));
    let dirty = green().answering(
        "git status --porcelain",
        exits(0, " M crates/wire/src/lib.rs\n"),
    );
    let ahead = pushed().answering("git rev-list --count", exits(0, "2\n"));
    let alone = pushed().answering("@{upstream}", exits(128, ""));
    let done = pushed();
    let said = |machine: &Machine| machine.written().first().map(|(_, text)| text.clone());

    assert_eq!(
        hook("stop", &dirty),
        [blocked(
            "The lints of `cargo xtask verify --fast` pass, and this tree holds work that no commit holds. If the change is finished, commit it as `to-a-pull-request.md` of the skill `shipping` says; if it is not, end the turn. This is said once for this tree."
        )]
    );
    assert_eq!(said(&dirty), Some(format!("{}\nsaid commit\n", identity())));
    assert_eq!(
        hook("stop", &ahead),
        [blocked(
            "The lints of `cargo xtask verify --fast` pass, and the branch `wt/x` holds 2 commit(s) that its upstream does not hold. If the change is finished, load the skill `shipping`, which says how it is pushed, read and landed; if it is not, end the turn. This is said once for this head."
        )]
    );
    assert_eq!(said(&ahead), Some(format!("{}\nsaid land\n", identity())));
    assert_eq!(
        hook("stop", &alone),
        [blocked(
            "The lints of `cargo xtask verify --fast` pass, and the branch `wt/x` has no upstream. If the change is finished, load the skill `shipping`, which says how it is pushed, read and landed; if it is not, end the turn. This is said once for this head."
        )]
    );
    assert_eq!(hook("stop", &done), Vec::<String>::new());
    assert_eq!(said(&done), Some(format!("{}\nsaid green\n", identity())));
    assert_eq!(
        done.started(),
        [
            "git symbolic-ref --quiet --short HEAD",
            "git rev-parse --git-dir",
            "git rev-parse --show-toplevel",
            "git rev-parse --verify --quiet origin/main^{commit}",
            "git rev-parse --verify --quiet main^{commit}",
            "git merge-base 0123456789abcdef0123 HEAD",
            "git diff --name-status -z --no-renames --relative 0123456789abcdef0123",
            "git ls-files -z --others --exclude-standard",
            "git rev-parse HEAD",
            "git hash-object -- crates/wire/src/lib.rs",
            "cargo xtask verify --fast",
            "git status --porcelain --untracked-files=all",
            "git rev-parse --abbrev-ref --symbolic-full-name @{upstream}",
            "git rev-list --count @{upstream}..HEAD",
        ]
    );
}
