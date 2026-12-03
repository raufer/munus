// SPDX-License-Identifier: Apache-2.0
//! The known findings and `KNOWN-001`, each rule with a case that must fail
//! and a control that passes; `TEST-016`'s are in `weakened.rs`. Each case under `cases/known/` was
//! recorded on a scratch git repository: a branch with its commits, with and
//! without each trailer, run through `cargo xtask verify`. It holds what the
//! run printed, what git, ast-grep and `cargo metadata` answered it, and the
//! files it read; the fake machine answers with them, and the run here must
//! print what the real one printed.

use xtask::context::Context;
use xtask::finding::Exit;
use xtask::known::list::PRODUCERS;
use xtask::stages::graph::Graph;

use crate::fake::{Answer, Fake, exits, heads, run, tool_lines};

/// Returns the fake machine of a recorded case, the arguments it ran with,
/// and what it printed. A case is sections, each `=== <title>`, a newline,
/// its body exactly as the run met it, and a newline; `=== end` closes it.
/// The title `$ <command line>` holds what a program answered, its exit on
/// the body's first line, and `stderr of $ <command line>`, after it, what
/// that program printed on standard error; any other path is a file the run
/// read.
pub fn recorded(case: &str) -> (Fake, String, Vec<String>) {
    let mut fake = Fake::clean();
    let mut args = None;
    let mut printed = Vec::new();
    let case = case.strip_prefix("=== ").unwrap_or(case);
    for section in case.split("\n=== ") {
        let (title, body) = section.split_once('\n').unwrap_or((section, ""));
        if let Some(header) = title.strip_prefix("case ") {
            args = header
                .split('`')
                .nth(1)
                .map(|line| line.strip_prefix("cargo ").unwrap_or(line))
                .and_then(|line| line.strip_prefix("xtask "))
                .map(str::to_owned);
        } else if title == "verify" {
            printed = body.lines().map(str::to_owned).collect();
        } else if let Some(command) = title.strip_prefix("stderr of $ ") {
            let command = command.replace("\\n", "\n");
            if let Some((_, Answer::Exits(_, _, stderr))) =
                fake.answers.iter_mut().find(|(key, _)| *key == command)
            {
                body.clone_into(stderr);
            }
        } else if let Some(command) = title.strip_prefix("$ ") {
            let (code, stdout) = body.split_once('\n').unwrap_or((body, ""));
            let code = code
                .strip_prefix("exit ")
                .and_then(|code| code.parse().ok());
            fake = fake.answering(
                &command.replace("\\n", "\n"),
                exits(code.unwrap_or(0), stdout),
            );
        } else if title != "end" {
            fake = fake.with_file(title, body);
        }
    }
    (fake, args.unwrap_or_default(), printed)
}

/// Runs a recorded case and checks that it printed what the real run
/// printed, with the exit that earns; returns the start of each line.
pub fn replayed(case: &str) -> Vec<String> {
    let (fake, args, printed) = recorded(case);

    let run = run(&args, &fake);

    assert_eq!(run.out, printed);
    let exit = if printed.is_empty() {
        Exit::Clean
    } else {
        Exit::Findings
    };
    assert_eq!(run.exit, exit);
    heads(&run.out)
}

pub const NONE: [&str; 0] = [];

mod entries;

/// An entry that the base lacks is `KNOWN-001` without a trailer, and its finding is not reported.
///
/// Scenario: a recorded branch adds two entries to `known.toml`, one for a
/// planted file of 520 lines (`STRUCT-001`) and one for a planted test that
/// asserts nothing (`TEST-017`), and no commit carries a trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - its findings are two `KNOWN-001`, at `known.toml:10` and at
///   `known.toml:13`, one for each entry, and neither entry's own finding.
#[test]
fn an_entry_the_base_lacks_is_known_001_without_a_trailer_and_its_finding_is_not_reported() {
    assert_eq!(
        replayed(include_str!("cases/known/known-new.txt")),
        ["[KNOWN-001] known.toml:10", "[KNOWN-001] known.toml:13"]
    );
}

/// A trailer that names each entry the change adds admits it.
///
/// Scenario: the same two entries, and a commit of the branch carries a
/// `Known-Finding` trailer that names each.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_trailer_that_names_each_new_entry_admits_it() {
    assert_eq!(
        replayed(include_str!("cases/known/known-new-named.txt")),
        NONE
    );
}

/// A trailer that names another entry does not admit this one.
///
/// Scenario: the same two entries, and a commit of the branch carries a
/// `Known-Finding` trailer that names the entry of `STRUCT-001` alone.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `KNOWN-001` finding at `known.toml:13`, the entry of `TEST-017`.
#[test]
fn a_trailer_that_names_another_entry_does_not_admit_this_one() {
    assert_eq!(
        replayed(include_str!("cases/known/known-other-named.txt")),
        ["[KNOWN-001] known.toml:13"]
    );
}

/// A finding that `known.toml` does not list is reported.
///
/// Scenario: a recorded change on a base whose `known.toml` lists nothing; the
/// tree holds a planted file of 520 lines, and the change edits a file of
/// planted tests, one of which asserts nothing.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two findings, in order: `STRUCT-001` at
///   `tools/xtask/src/rules/planted/big.rs:501` and `TEST-017` at
///   `tools/xtask/src/rules/planted/tests.rs:14`.
#[test]
fn an_unlisted_finding_is_reported() {
    assert_eq!(
        replayed(include_str!("cases/known/known-unlisted.txt")),
        [
            "[STRUCT-001] tools/xtask/src/rules/planted/big.rs:501",
            "[TEST-017] tools/xtask/src/rules/planted/tests.rs:14",
        ]
    );
}

/// A listed finding is not reported after an edit elsewhere moves its line.
///
/// Scenario: a recorded change on a base whose `known.toml` lists the planted
/// test that asserts nothing; the change edits the same file elsewhere, which
/// moves the test's line.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_listed_finding_is_not_reported_after_an_edit_elsewhere_moves_its_line() {
    assert_eq!(replayed(include_str!("cases/known/known-listed.txt")), NONE);
}

/// An entry whose finding is gone is a finding of the list.
///
/// Scenario: a recorded change on a base whose `known.toml` lists the planted
/// test that asserts nothing; the change edits the test so that it gives the
/// finding no more, and leaves the entry.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `[known]` finding at `known.toml:23`, the entry.
#[test]
fn an_entry_whose_finding_is_gone_is_a_finding_of_the_list() {
    assert_eq!(
        replayed(include_str!("cases/known/known-stale.txt")),
        ["[known] known.toml:23"]
    );
}

/// The same change passes once the stale entry is removed.
///
/// Scenario: the same recorded change to the planted test, which also removes
/// its entry from `known.toml`.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn the_same_change_passes_once_the_stale_entry_is_removed() {
    assert_eq!(
        replayed(include_str!("cases/known/known-stale-removed.txt")),
        NONE
    );
}

/// A run that does not run the stage of an entry does not call it stale.
///
/// Scenario: the recorded change that leaves the entry of the planted test
/// stale, run with `verify --tests`, which does not run `ast-grep`, the stage
/// whose finding the entry records.
///
/// Expected behavior:
/// - `verify --tests` exits 0 and prints no finding;
/// - a note says that `ast-grep` did not run, since `--tests` runs the tests
///   alone;
/// - the stage's scan by the structural rules never ran.
#[test]
fn a_run_that_does_not_run_the_stage_of_an_entry_does_not_call_it_stale() {
    let case = include_str!("cases/known/known-stale-unjudged.txt");
    let (fake, args, _) = recorded(case);

    let run = run(&args, &fake);

    assert_eq!((run.exit, run.out), (Exit::Clean, Vec::<String>::new()));
    assert!(
        run.err
            .contains(&"note: `ast-grep` did not run. `--tests` runs the tests alone.".to_owned())
    );
    assert!(!fake.ran(
        "ast-grep scan --config tools/xtask/src/rules/ast-grep/sgconfig.yml --no-ignore dot --no-ignore hidden --globs !.git --json=stream"
    ));
}

/// A raised size is `KNOWN-001` without a trailer.
///
/// Scenario: a recorded change on a base whose `known.toml` admits the planted
/// file at a size of 520; the change grows the file to 530 lines and raises
/// the entry's size to 530, and no commit carries a trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `KNOWN-001` finding at `known.toml:20`.
#[test]
fn a_raised_size_is_known_001_without_a_trailer() {
    assert_eq!(
        replayed(include_str!("cases/known/known-size-raised.txt")),
        ["[KNOWN-001] known.toml:20"]
    );
}

/// A trailer that names the entry admits its raised size.
///
/// Scenario: the same recorded change, and a commit of the branch carries a
/// `Known-Finding` trailer that names the entry.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_trailer_that_names_the_entry_admits_its_raised_size() {
    assert_eq!(
        replayed(include_str!("cases/known/known-size-raised-named.txt")),
        NONE
    );
}

/// A file grown past the size its entry admits is reported.
///
/// Scenario: a recorded change on a base whose `known.toml` admits the planted
/// file at a size of 520; the change grows the file to 530 lines and leaves
/// the entry as it was.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `STRUCT-001` finding at `tools/xtask/src/rules/planted/big.rs:501`.
#[test]
fn a_file_grown_past_the_size_its_entry_admits_is_reported() {
    assert_eq!(
        replayed(include_str!("cases/known/known-size-grown.txt")),
        ["[STRUCT-001] tools/xtask/src/rules/planted/big.rs:501"]
    );
}

/// A size above what the file holds must come down.
///
/// Scenario: a recorded change on a base whose `known.toml` admits the planted
/// file at a size of 520; the change shrinks the file to 510 lines and leaves
/// the entry as it was.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `[known]` finding at `known.toml:20`.
#[test]
fn a_size_above_what_the_file_holds_must_come_down() {
    assert_eq!(
        replayed(include_str!("cases/known/known-size-slack.txt")),
        ["[known] known.toml:20"]
    );
}

/// A lint that may never be listed is refused, and a trailer cannot admit it.
///
/// Scenario: a recorded change adds to `known.toml` a table of `GUIDE-002`, an
/// allowance, and a table of `clippy::too_many_lines`, which no stage that
/// judges the list produces, and a commit carries a trailer that names each;
/// the tree holds the planted file of 520 lines and the planted test that
/// asserts nothing.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives four findings, in order: `[known]` at `known.toml:9` and at
///   `known.toml:12`, one for each table, then `STRUCT-001` at
///   `tools/xtask/src/rules/planted/big.rs:501` and `TEST-017` at
///   `tools/xtask/src/rules/planted/tests.rs:7`.
#[test]
fn a_lint_that_may_never_be_listed_is_refused_and_a_trailer_cannot_admit_it() {
    assert_eq!(
        replayed(include_str!("cases/known/known-never.txt")),
        [
            "[known] known.toml:9",
            "[known] known.toml:12",
            "[STRUCT-001] tools/xtask/src/rules/planted/big.rs:501",
            "[TEST-017] tools/xtask/src/rules/planted/tests.rs:7",
        ]
    );
}

/// Two findings whose lines read the same are both reported, with the entry's fault.
///
/// Scenario: a recorded change on a base whose `known.toml` lists the planted
/// test that asserts nothing; the change adds a second test whose line reads
/// the same, so that the entry matches two findings.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives three findings, in order: `[known]` at `known.toml:23`, and
///   `TEST-017` at `tools/xtask/src/rules/planted/tests.rs:13` and at line 23.
#[test]
fn two_findings_whose_lines_read_the_same_are_both_reported_with_the_entry_s_fault() {
    assert_eq!(
        replayed(include_str!("cases/known/known-ambiguous.txt")),
        [
            "[known] known.toml:23",
            "[TEST-017] tools/xtask/src/rules/planted/tests.rs:13",
            "[TEST-017] tools/xtask/src/rules/planted/tests.rs:23",
        ]
    );
}

/// Replays a recorded case and returns the notes it wrote.
fn notes(case: &str) -> Vec<String> {
    let (fake, args, _) = recorded(case);
    run(&args, &fake).err
}

/// On a base of `HEAD`, an uncommitted entry is `KNOWN-001`, and the note says that no trailer was read.
///
/// Scenario: a recorded run against the base `HEAD`, with the two entries added
/// to `known.toml` and not committed.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with two
///   `KNOWN-001` findings, at `known.toml:10` and at `known.toml:13`;
/// - a note ends by saying that the base is `HEAD`, so the branch holds no
///   commit of its own and no trailer was read.
#[test]
fn on_a_base_of_head_an_uncommitted_entry_is_known_001_and_the_note_says_no_trailer_was_read() {
    let case = include_str!("cases/known/no-base-uncommitted.txt");

    assert_eq!(
        replayed(case),
        ["[KNOWN-001] known.toml:10", "[KNOWN-001] known.toml:13"]
    );
    assert!(notes(case).iter().any(|note| note.ends_with(
        "The base is `HEAD`, so the branch holds no commit of its own and no trailer was read."
    )));
}

/// On a base of `HEAD`, a committed entry is part of the base.
///
/// Scenario: a recorded run against the base `HEAD`, with the two entries
/// committed and nothing uncommitted.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn on_a_base_of_head_a_committed_entry_is_part_of_the_base() {
    assert_eq!(
        replayed(include_str!("cases/known/no-base-committed.txt")),
        NONE
    );
}

/// In a repository with no commit, every entry counts as added, and no trailer admits one.
///
/// Scenario: a recorded run in a repository that holds no commit, whose
/// `known.toml` holds the two entries.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with two
///   `KNOWN-001` findings, at `known.toml:10` and at `known.toml:13`;
/// - a note ends by saying that the repository holds no commit, so every entry
///   counts as added, and no trailer can admit one.
#[test]
fn in_a_repository_with_no_commit_every_entry_counts_as_added_and_no_trailer_admits_one() {
    let case = include_str!("cases/known/no-commit.txt");

    assert_eq!(
        replayed(case),
        ["[KNOWN-001] known.toml:10", "[KNOWN-001] known.toml:13"]
    );
    assert!(notes(case).iter().any(|note| note.ends_with(
        "The repository holds no commit, so every entry counts as added, and no trailer can admit one."
    )));
}

/// A trailer in a commit cut from a shallow history admits nothing.
///
/// Scenario: a recorded branch that adds the two entries, cloned shallow, so
/// that the commit that carries their trailers is cut from its history.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with two
///   `KNOWN-001` findings, at `known.toml:20` and at `known.toml:23`.
#[test]
fn a_trailer_in_a_commit_cut_from_a_shallow_history_admits_nothing() {
    assert_eq!(
        replayed(include_str!("cases/known/shallow-cut.txt")),
        ["[KNOWN-001] known.toml:20", "[KNOWN-001] known.toml:23"]
    );
}

/// The same branch, deepened, reads the trailer and admits its entries.
///
/// Scenario: the same recorded branch, with its history deepened, so that git
/// reads the commit that carries the trailers.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn the_same_branch_deepened_reads_the_trailer_and_admits_its_entries() {
    assert_eq!(
        replayed(include_str!("cases/known/shallow-deepened.txt")),
        NONE
    );
}

/// A listed finding of the map is not reported, and an entry it does not produce is stale.
///
/// Scenario: a planted workspace in which `machine` depends on the fake
/// `door-memory` and on the suite `door-suite`, and the host `server` on
/// `door-memory`, three faults of `MAP-012` that the real run printed;
/// `known.toml` lists the host's `door-memory`, and a `door-suite` of the host,
/// which it does not declare.
///
/// Expected behavior:
/// - the real run printed three findings;
/// - `verify --fast` gives three findings, in order: `MAP-012` at
///   `crates/contexts/plane/application/machine/Cargo.toml:13` and at line 14,
///   and `[known]` at `known.toml:3`, the entry that no finding matches;
/// - the note of `map` says that it ran with 3 findings and 0 failed tools.
#[test]
fn a_listed_finding_of_the_map_is_not_reported_and_an_entry_it_does_not_produce_is_stale() {
    let (fake, printed) = crate::map::planted(include_str!("cases/map/map-012.txt"));
    let fake = fake.with_file(
        "/r/known.toml",
        r#"[MAP-012]
"crates/hosts/server/Cargo.toml: door-memory = { path = \"../../contexts/plane/ports/door-memory\", package = \"munus-door-memory\" }" = "the host's fake, until the door has an adapter"
"crates/hosts/server/Cargo.toml: door-suite = { path = \"../../contexts/plane/ports/door-suite\", package = \"munus-door-suite\" }" = "a dependency that the host does not declare"
"#,
    );

    let run = run("verify --fast", &fake);

    assert_eq!(printed.len(), 3);
    assert_eq!(
        heads(&run.out),
        [
            "[MAP-012] crates/contexts/plane/application/machine/Cargo.toml:13",
            "[MAP-012] crates/contexts/plane/application/machine/Cargo.toml:14",
            "[known] known.toml:3",
        ]
    );
    assert!(
        run.err
            .iter()
            .any(|note| note.starts_with("note: `map` ran in")
                && note.ends_with("with 3 finding(s) and 0 failed tool(s)."))
    );
}

/// A stage whose tool failed judges no entry stale.
///
/// Scenario: outside git, `ast-grep` is not on `PATH`, and `known.toml` lists
/// a finding of `TEST-017`.
///
/// Expected behavior:
/// - `verify --fast` exits 2 and prints no finding.
#[test]
fn a_stage_whose_tool_failed_judges_no_entry_stale() {
    let fake = Fake::clean()
        .answering("ast-grep", Answer::Missing)
        .with_file(
            "/r/known.toml",
            "[TEST-017]\n\"tools/xtask/src/a.rs: fn kept() {}\" = \"kept\"\n",
        );

    let run = run("verify --fast", &fake);

    assert_eq!(
        (run.exit, run.out),
        (Exit::ToolFailed, Vec::<String>::new())
    );
}

/// A map with a fault judges no entry of the map stale.
///
/// Scenario: `crates/map.toml` does not parse, and `known.toml` lists a finding
/// of `MAP-001`.
///
/// Expected behavior:
/// - its one finding is `[map]` at `crates/map.toml:1`.
#[test]
fn a_map_with_a_fault_judges_no_entry_of_the_map_stale() {
    let fake = Fake::clean()
        .with_file("/r/crates/map.toml", "rows = [\n")
        .with_file(
            "/r/known.toml",
            "[MAP-001]\n\"crates/utils/egress/Cargo.toml: wire = { path = \\\"../../wire\\\" }\" = \"kept\"\n",
        );

    let run = run("verify --fast", &fake);

    assert_eq!(heads(&run.out), ["[map] crates/map.toml:1"]);
}

/// A second crate of the workspace, as `cargo metadata --no-deps` lists one.
const OTHER: &str = r#"{"name":"other","manifest_path":"/r/crates/utils/other/Cargo.toml","dependencies":[],"targets":[{"name":"other","kind":["lib"]}]}"#;

/// An entry outside the crates that its stage covered is not judged stale.
///
/// Scenario: in git, a workspace of `xtask` and a second crate, `other`, under
/// `utils`; `known.toml` lists a finding of `TEST-017` in `other`, and ast-grep
/// finds nothing. The change is to the source of `xtask` in one run, and to
/// the source of `other` in the other.
///
/// Expected behavior:
/// - with the change to `xtask`, `verify --fast` prints no finding;
/// - in that run, the stage `ast-grep` ran;
/// - with the change to `other`, its one finding is `[known]` at
///   `known.toml:2`.
#[test]
fn an_entry_outside_the_crates_that_its_stage_covered_is_not_judged_stale() {
    let metadata = crate::fake::metadata("0.13.6").replace(
        "],\"workspace_root\"",
        &format!(",{OTHER}],\"workspace_root\""),
    );
    // ast-grep prints nothing when nothing matches, so every run of its stage
    // finds the entry's finding gone.
    let fake = |changed: &str| {
        Fake::clean()
            .in_git(changed, "")
            .answering("cargo metadata", exits(0, &metadata))
            .with_file(
                "/r/known.toml",
                "[TEST-017]\n\"crates/utils/other/src/lib.rs: fn kept() {}\" = \"kept\"\n",
            )
    };

    let elsewhere = run("verify --fast", &fake("M\0tools/xtask/src/finding.rs\0"));
    let there = run("verify --fast", &fake("M\0crates/utils/other/src/lib.rs\0"));

    assert_eq!(elsewhere.out, Vec::<String>::new());
    assert!(
        elsewhere
            .err
            .iter()
            .any(|note| note.starts_with("note: `ast-grep` ran in"))
    );
    assert_eq!(heads(&there.out), ["[known] known.toml:2"]);
}

/// Each stage whose findings the list may hold is in the standard list.
///
/// Scenario: the standard stages on the clean machine, and the stages whose
/// findings `known.toml` may hold, as `PRODUCERS` lists them.
///
/// Expected behavior:
/// - each stage that `PRODUCERS` names is among the standard stages;
/// - the stage `known` is among them too.
#[test]
fn each_stage_whose_findings_the_list_may_hold_is_in_the_standard_list() {
    let fake = Fake::clean();
    let context = Context::load(&fake).expect("the fake answers cargo metadata");

    let names: Vec<String> = xtask::stages::standard(&context, &Graph::read(&context, &fake))
        .iter()
        .map(|stage| stage.name().to_owned())
        .collect();

    for producer in PRODUCERS {
        assert!(
            names.contains(&producer.stage.to_owned()),
            "{}",
            producer.stage
        );
    }
    assert!(names.contains(&"known".to_owned()));
}

/// Outside a git repository, the list's form alone is judged, and the note says so.
///
/// Scenario: the clean machine stands outside a git repository, and
/// `known.toml` lists a finding of `TEST-017` whose key holds no line of code.
///
/// Expected behavior:
/// - its one finding is `[known]` at `known.toml:2`;
/// - the note of `known` says that it ran with 1 finding, and that, the
///   changed set being unknown, it judged the form of `known.toml` alone,
///   compared no entry with a base, and no test;
/// - neither `git log` nor ast-grep's inline rules ran.
#[test]
fn outside_a_git_repository_the_list_s_form_alone_is_judged_and_the_note_says_so() {
    let fake = Fake::clean().with_file("/r/known.toml", "[TEST-017]\n\"a.rs\" = \"no line\"\n");

    let run = run("verify --fast", &fake);

    assert_eq!(heads(&run.out), ["[known] known.toml:2"]);
    assert!(run.err.contains(&"note: `known` ran in 0.00 s, with 1 finding(s) and 0 failed tool(s). The changed set is unknown, so it judged the form of `known.toml` alone: no entry was compared with a base, and no test.".to_owned()));
    assert!(!fake.ran("git log") && !fake.ran("--inline-rules"));
}

/// What git 2.50.1 printed on standard error for `git log` over a range
/// whose base it does not hold.
const UNKNOWN_BASE: &str = "fatal: ambiguous argument '0123456789ab..HEAD': unknown revision or path not in the working tree.\nUse '--' to separate paths from revisions, like this:\n'git <command> [<revision>...] -- [<file>...]'\n";

/// A branch whose commits git cannot read is a tool failure of git, and never a pass.
///
/// Scenario: in git, the change modifies `known.toml`, and `git log` over the
/// branch exits 128, saying, as git 2.50.1 does, that it does not know the
/// base.
///
/// Expected behavior:
/// - `verify --fast` exits 2;
/// - its one tool line says that `git log` failed while the branch was read,
///   quotes git's first line, and gives the fix to read the error in the
///   repository, with `git fetch --deepen` for a shallow history.
#[test]
fn a_branch_whose_commits_git_cannot_read_is_git_s_failure_and_never_a_pass() {
    let fake = Fake::clean()
        .in_git("M\0known.toml\0", "")
        .answering(
            "git log",
            Answer::Exits(128, String::new(), UNKNOWN_BASE.to_owned()),
        )
        .with_file("/r/known.toml", "");

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `git` failed: `git log` failed while the branch was read. It printed: fatal: ambiguous argument '0123456789ab..HEAD': unknown revision or path not in the working tree. — fix: Run `git log` in the repository to read its error, and correct what stops it; a shallow history needs `git fetch --deepen`."
        ]
    );
}

/// A missing ast-grep is its tool failure, and no test is taken for kept.
///
/// Scenario: in git, the change modifies `tools/xtask/src/finding.rs`, which
/// the base holds, and `ast-grep` is not on `PATH`.
///
/// Expected behavior:
/// - `verify --fast` exits 2;
/// - its tool lines include that `ast-grep` was not found on `PATH`, with the
///   fix to install its pinned version.
#[test]
fn a_missing_ast_grep_is_its_failure_and_no_test_is_taken_for_kept() {
    let fake = Fake::clean()
        .in_git("M\0tools/xtask/src/finding.rs\0", "")
        .answering("git ls-tree", exits(0, "tools/xtask/src/finding.rs\0"))
        .answering("ast-grep", Answer::Missing);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert!(tool_lines(&run.err).contains(&"tool `ast-grep` failed: The program `ast-grep` was not found on `PATH`. — fix: Install it with `cargo install --locked ast-grep --version 0.51.3`."));
}
