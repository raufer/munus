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
                .and_then(|line| line.strip_prefix("cargo xtask "))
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

#[test]
fn an_entry_the_base_lacks_is_known_001_without_a_trailer_and_its_finding_is_not_reported() {
    assert_eq!(
        replayed(include_str!("cases/known/known-new.txt")),
        ["[KNOWN-001] known.toml:10", "[KNOWN-001] known.toml:13"]
    );
}

#[test]
fn a_trailer_that_names_each_new_entry_admits_it() {
    assert_eq!(
        replayed(include_str!("cases/known/known-new-named.txt")),
        NONE
    );
}

#[test]
fn a_trailer_that_names_another_entry_does_not_admit_this_one() {
    assert_eq!(
        replayed(include_str!("cases/known/known-other-named.txt")),
        ["[KNOWN-001] known.toml:13"]
    );
}

#[test]
fn an_unlisted_finding_is_reported() {
    assert_eq!(
        replayed(include_str!("cases/known/known-unlisted.txt")),
        [
            "[STRUCT-001] tools/xtask/src/rules/planted/big.rs:501",
            "[TEST-017] tools/xtask/src/rules/planted/tests.rs:8",
        ]
    );
}

#[test]
fn a_listed_finding_is_not_reported_after_an_edit_elsewhere_moves_its_line() {
    assert_eq!(replayed(include_str!("cases/known/known-listed.txt")), NONE);
}

#[test]
fn an_entry_whose_finding_is_gone_is_a_finding_of_the_list() {
    assert_eq!(
        replayed(include_str!("cases/known/known-stale.txt")),
        ["[known] known.toml:13"]
    );
}

#[test]
fn the_same_change_passes_once_the_stale_entry_is_removed() {
    assert_eq!(
        replayed(include_str!("cases/known/known-stale-removed.txt")),
        NONE
    );
}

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
    assert!(!fake.ran("ast-grep scan --config"));
}

#[test]
fn a_raised_size_is_known_001_without_a_trailer() {
    assert_eq!(
        replayed(include_str!("cases/known/known-size-raised.txt")),
        ["[KNOWN-001] known.toml:10"]
    );
}

#[test]
fn a_trailer_that_names_the_entry_admits_its_raised_size() {
    assert_eq!(
        replayed(include_str!("cases/known/known-size-raised-named.txt")),
        NONE
    );
}

#[test]
fn a_file_grown_past_the_size_its_entry_admits_is_reported() {
    assert_eq!(
        replayed(include_str!("cases/known/known-size-grown.txt")),
        ["[STRUCT-001] tools/xtask/src/rules/planted/big.rs:501"]
    );
}

#[test]
fn a_size_above_what_the_file_holds_must_come_down() {
    assert_eq!(
        replayed(include_str!("cases/known/known-size-slack.txt")),
        ["[known] known.toml:10"]
    );
}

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

#[test]
fn two_findings_whose_lines_read_the_same_are_both_reported_with_the_entry_s_fault() {
    assert_eq!(
        replayed(include_str!("cases/known/known-ambiguous.txt")),
        [
            "[known] known.toml:13",
            "[TEST-017] tools/xtask/src/rules/planted/tests.rs:7",
            "[TEST-017] tools/xtask/src/rules/planted/tests.rs:11",
        ]
    );
}

/// Replays a recorded case and returns the notes it wrote.
fn notes(case: &str) -> Vec<String> {
    let (fake, args, _) = recorded(case);
    run(&args, &fake).err
}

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

#[test]
fn on_a_base_of_head_a_committed_entry_is_part_of_the_base() {
    assert_eq!(
        replayed(include_str!("cases/known/no-base-committed.txt")),
        NONE
    );
}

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

#[test]
fn a_trailer_in_a_commit_cut_from_a_shallow_history_admits_nothing() {
    assert_eq!(
        replayed(include_str!("cases/known/shallow-cut.txt")),
        ["[KNOWN-001] known.toml:10", "[KNOWN-001] known.toml:13"]
    );
}

#[test]
fn the_same_branch_deepened_reads_the_trailer_and_admits_its_entries() {
    assert_eq!(
        replayed(include_str!("cases/known/shallow-deepened.txt")),
        NONE
    );
}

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
