// SPDX-License-Identifier: Apache-2.0
//! The conformance kit's vectors, replayed against the kernel by the stage
//! `replay`: what wakes it, what it starts, what it reads back, the floor
//! under it and the note it gives. The replayer's lines here are what it
//! printed in a scratch copy of the tree, on the vectors that the reference
//! model recorded, one of them with its second step numbered 3; against the
//! kernel as it stands every other vector is out of scope at its first step,
//! and the replayer prints nothing on standard output for it.

use std::collections::{BTreeMap, BTreeSet};

use xtask::finding::Exit;
use xtask::stages::replay;
use xtask::stages::replay::judged;
use xtask::stages::replay::steps::{self, Recorded};

use super::floor::{TEST, vector};
use crate::fake::{Answer, Fake, exits, run, tool_lines};

/// The replay of the whole kit, as the stage starts it.
const REPLAY: &str = "cargo run --quiet -p replay -- --passed spec/passed.txt spec/vectors";

/// What the replayer printed for the vector whose second step is numbered 3.
const RENUMBERED: &str = "[replay] spec/vectors/test_budgets__test_a_budget_on_a_joined_message_is_refused.jsonl:3: The vector `test_budgets__test_a_budget_on_a_joined_message_is_refused` is not in the form, so it was not replayed. The step is numbered 3, and the steps are numbered from 1 in order, so it is 2. — fix: Record the vector again from the model, in the form that `tools/replay/schemas/line.v1.json` gives, rather than edit it by hand.";

/// The notes the replayer printed on standard error for that run.
const SUMMARY: &str = "note: 3 vectors, 0 steps: 0 passed, 1 failed, 2 out of scope\nnote: out of scope: 2 vectors at the first input or read not built: act rule\n";

/// The note of the stage once it has run with `findings` finding(s) and `failures` failed
/// tool(s), and the replayer gave the counts `counted`.
fn ran(findings: usize, failures: usize, counted: &str) -> String {
    format!(
        "note: `replay` ran in 0.00 s, with {findings} finding(s) and {failures} failed tool(s). It replayed {counted}, against the kernel's driver; a vector out of scope is no finding unless `spec/passed.txt` names it."
    )
}

/// The tree in git, with `tracked` changed against `main`.
fn changed(tracked: &str) -> Fake {
    Fake::clean().in_git(tracked, "")
}

/// A vector not in the form is one finding of the stage, as the replayer printed it.
///
/// Scenario: in git, a change to one vector under `spec/vectors/`, whose
/// second step is numbered 3; the replayer, started over the whole kit,
/// prints that vector as a failure and exits 1, as it did on the real tree,
/// with its summary on standard error.
///
/// Expected behavior:
/// - `verify --base main` exits 1;
/// - its one finding is the replayer's line, `[replay]` at the vector's line
///   3, whole;
/// - it started the replayer over `spec/vectors`, as cargo runs it;
/// - the stage's note counts one finding and no failed tool, and gives the
///   replayer's counts: 3 vectors, 0 passed, 1 failed and 2 out of scope.
#[test]
fn a_vector_not_in_the_form_is_one_finding_of_the_stage_as_the_replayer_printed_it() {
    let fake = changed(
        "M\0spec/vectors/test_budgets__test_a_budget_on_a_joined_message_is_refused.jsonl\0",
    )
    .answering(
        REPLAY,
        Answer::Exits(1, format!("{RENUMBERED}\n"), SUMMARY.to_owned()),
    );

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [RENUMBERED]);
    assert!(fake.ran(REPLAY));
    assert!(run.err.contains(&ran(
        1,
        0,
        "3 vectors: 0 passed, 1 failed and 2 out of scope"
    )));
}

/// Against the kernel as it stands the whole kit is out of scope, and the stage finds nothing.
///
/// Scenario: in git, a change to the replayer's source; the replayer, over
/// the whole kit, prints nothing on standard output and exits 0, every vector
/// out of scope at its first step.
///
/// Expected behavior:
/// - `verify --base main` exits 0, with no finding;
/// - it started the replayer over `spec/vectors`, held to `spec/passed.txt`;
/// - the stage's note counts no finding and no failed tool, and gives the
///   replayer's counts: 2160 vectors, all out of scope.
#[test]
fn against_the_kernel_as_it_stands_the_whole_kit_is_out_of_scope_and_the_stage_finds_nothing() {
    let fake = changed("M\0tools/replay/src/form.rs\0").answering(
        REPLAY,
        Answer::Exits(
            0,
            String::new(),
            "note: 2160 vectors, 0 steps: 0 passed, 0 failed, 2160 out of scope\n".to_owned(),
        ),
    );

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, Vec::<String>::new());
    assert!(fake.ran(REPLAY));
    assert!(run.err.contains(&ran(
        0,
        0,
        "2160 vectors: 0 passed, 0 failed and 2160 out of scope"
    )));
}

/// The vectors, the replayer, the kernel and the workspace's build each wake the stage, and nothing else does.
///
/// Scenario: in git, a table of changes of one path each: a vector, the
/// floor, the replayer's source, a file of the kernel, the root `Cargo.lock`,
/// a page of the documentation and a file of the reference model. What
/// varies is the path; the replayer finds nothing.
///
/// Expected behavior:
/// - each of the first five starts the replayer over `spec/vectors`;
/// - neither the page nor the model starts it, and the stage's note says that
///   the change touches no vector, not `spec/passed.txt`, nothing of `replay`
///   or the kernel, and not the workspace's build.
#[test]
fn the_vectors_the_replayer_the_kernel_and_the_build_each_wake_the_stage_and_nothing_else_does() {
    let wakes = [
        "spec/vectors/test_grants__test_a_grant.jsonl",
        "spec/passed.txt",
        "tools/replay/src/kernel.rs",
        "crates/contexts/plane/domain/kernel/src/lib.rs",
        "Cargo.lock",
    ];
    let sleeps = ["docs/kit.md", "models/reference/record/record.py"];

    for path in wakes {
        let fake = changed(&format!("M\0{path}\0"));
        run("verify --base main", &fake);
        assert!(fake.ran(REPLAY), "{path}");
    }
    for path in sleeps {
        let fake = changed(&format!("M\0{path}\0"));
        let run = run("verify --base main", &fake);
        assert!(!fake.ran(REPLAY), "{path}");
        assert!(
            run.err.contains(
                &"note: `replay` did not run. The change touches no vector under `spec/vectors/`, not `spec/passed.txt`, nothing of `replay` or the kernel, and not the workspace's build."
                    .to_owned()
            ),
            "{path}"
        );
    }
}

/// A replayer that ends with no finding and a failure is the tool's failure, not a clean run.
///
/// Scenario: in git, a change to one vector; the replayer cannot read a path
/// it is given, prints its failure on standard error and exits 2, with
/// nothing on standard output.
///
/// Expected behavior:
/// - `verify --base main` exits 2, with no finding;
/// - its one failed tool is `replay`, whose message names `cargo run`, gives
///   its exit code and the replayer's last words, and whose fix runs it alone.
#[test]
fn a_replayer_that_ends_with_no_finding_and_a_failure_is_the_tool_s_failure_not_a_clean_run() {
    let fake = changed("M\0spec/vectors/test_grants__test_a_grant.jsonl\0").answering(
        REPLAY,
        Answer::Exits(
            2,
            String::new(),
            "tool `replay` failed: `spec/vectors` cannot be read: No such file or directory (os error 2). — fix: Give a vector file or a folder of them.\n".to_owned(),
        ),
    );

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `replay` failed: `cargo run` ended with code 2 and reported no finding. It printed: tool `replay` failed: `spec/vectors` cannot be read: No such file or directory (os error 2). — fix: Give a vector file or a folder of them. — fix: Run `cargo run --quiet -p replay -- --passed spec/passed.txt spec/vectors` alone to read the whole of its output, and correct what stops it."
        ]
    );
}

/// A line of the replayer's report is read back whole, and a line of no finding is no finding.
///
/// Scenario: the replayer's line for the vector whose second step is
/// numbered 3, a note of its summary, and a line that names a path but holds
/// no fix.
///
/// Expected behavior:
/// - the replayer's line reads back as the same line, whole;
/// - neither the note nor the line without a fix is a finding.
#[test]
fn a_line_of_the_replayer_s_report_is_read_back_whole_and_a_line_of_no_finding_is_no_finding() {
    assert_eq!(
        replay::finding(RENUMBERED).map(|found| found.to_string()),
        Some(RENUMBERED.to_owned())
    );
    assert_eq!(
        replay::finding("note: 3 vectors, 0 steps: 0 passed, 1 failed, 2 out of scope"),
        None
    );
    assert_eq!(
        replay::finding("[replay] spec/vectors/v.jsonl:3: The vector `v` failed."),
        None
    );
}

/// What the replayer printed, in a real run, for a vector that a floor names on its line 5
/// and that is now out of scope, with the floor's path as the stage gives it.
const OUT_OF_SCOPE: &str = "[replay] spec/passed.txt:5: The vector `test_hypotheses__test_h2_one_record_for_what_is_owed_True_` passed, and is now out of scope at step 1, where `act rule` is not built. — fix: Mend the kernel so that the vector passes again; a vector that passed stays passed.";

/// A floor whose names are `names`, under a line of comment.
fn floor(names: &[&str]) -> String {
    let mut text = "# The vectors of `vectors/` that pass.\n".to_owned();
    for name in names {
        text.push_str(name);
        text.push('\n');
    }
    text
}

/// A vector the floor names that is now out of scope is one finding of the stage, as the
/// replayer printed it.
///
/// Scenario: in git, a change to a file of the kernel; the replayer, held to
/// `spec/passed.txt`, finds a vector the floor names out of scope at its first
/// step, prints that breach and exits 1, with its summary of one vector out of
/// scope.
///
/// Expected behavior:
/// - `verify --base main` exits 1;
/// - its one finding is the replayer's line, at the floor's line 5, whole;
/// - the stage's note counts one finding, and gives the replayer's counts:
///   2160 vectors, all out of scope.
#[test]
fn a_named_vector_now_out_of_scope_is_one_finding_of_the_stage_as_the_replayer_printed_it() {
    let fake = changed("M\0crates/contexts/plane/domain/kernel/src/lib.rs\0").answering(
        REPLAY,
        Answer::Exits(
            1,
            format!("{OUT_OF_SCOPE}\n"),
            "note: 2160 vectors, 0 steps: 0 passed, 0 failed, 2160 out of scope\n".to_owned(),
        ),
    );

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [OUT_OF_SCOPE]);
    assert!(run.err.contains(&ran(
        1,
        0,
        "2160 vectors: 0 passed, 0 failed and 2160 out of scope"
    )));
}

/// What the replayer printed, in a real run over a copy of the kit, for a floor whose line 5
/// names a vector mistyped and whose line 6 names a vector since recorded under another name,
/// beside a copy of a vector under a file name its head does not give.
const RENAMED: [&str; 4] = [
    "[replay] spec/vectors/a_copy_under_another_name.jsonl:1: The vector `a_copy_under_another_name` is not in the form, so it was not replayed. Its head names it `test_budgets__test_a_cost_on_a_task_with_no_budgeted_task_above_counts_against_no_budget`, and its file `a_copy_under_another_name.jsonl`; a vector's head names it as its file does. — fix: Record the vector again from the model, in the form that `tools/replay/schemas/line.v1.json` gives, rather than edit it by hand.",
    "[replay] spec/passed.txt:1: The vector `test_budgets__test_a_budget_on_a_joined_message_is_refused_renamed` passes, and the file does not name it. — fix: Run `cargo run -q -p replay -- --write spec/passed.txt spec/vectors`, and commit what it writes.",
    "[replay] spec/passed.txt:5: The file names `test_budgets__test_a_budget_on_a_joined_mesage_is_refused`, and no vector of `spec/vectors` is named so. — fix: Run `cargo run -q -p replay -- --write spec/passed.txt spec/vectors`, which drops each name of no vector, and commit what it writes.",
    "[replay] spec/passed.txt:6: The file names `test_budgets__test_a_budget_on_a_joined_message_is_refused`, and no vector of `spec/vectors` is named so. — fix: Run `cargo run -q -p replay -- --write spec/passed.txt spec/vectors`, which drops each name of no vector, and commit what it writes.",
];

/// A name of no vector is a finding of the stage, as the replayer printed it, beside the
/// other breaches of the same run.
///
/// Scenario: in git, a change that records a vector of the floor again under
/// another name, copies another vector under a file name its head does not
/// give, and names a vector mistyped on the floor's line 5; the replayer, held
/// to `spec/passed.txt`, printed in a real run the copy as not in the form, the
/// renamed vector as passing unnamed, and the mistyped name and the name left
/// behind as names of no vector, and exited 1.
///
/// Expected behavior:
/// - `verify --base main` exits 1;
/// - its findings are the replayer's four lines, each whole, in the order of
///   their paths: the floor's three by line, then the copy's;
/// - the stage's note counts four findings, and gives the replayer's counts:
///   2164 vectors, 447 passed, 1 failed and 1716 out of scope.
#[test]
fn a_name_of_no_vector_is_a_finding_of_the_stage_as_the_replayer_printed_it() {
    let fake = changed("M\0spec/passed.txt\0D\0spec/vectors/test_budgets__test_a_budget_on_a_joined_message_is_refused.jsonl\0A\0spec/vectors/test_budgets__test_a_budget_on_a_joined_message_is_refused_renamed.jsonl\0A\0spec/vectors/a_copy_under_another_name.jsonl\0")
        .answering(
            REPLAY,
            Answer::Exits(
                1,
                format!("{}\n", RENAMED.join("\n")),
                "note: 2164 vectors, 6833 steps: 447 passed, 1 failed, 1716 out of scope\n"
                    .to_owned(),
            ),
        );

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [RENAMED[1], RENAMED[2], RENAMED[3], RENAMED[0]]);
    assert!(run.err.contains(&ran(
        4,
        0,
        "2164 vectors: 447 passed, 1 failed and 1716 out of scope"
    )));
}

/// A floor that drops a name the base held, while its vector is still recorded, is one
/// finding, and a name whose vector the base did not hold is none.
///
/// Scenario: in git, a change to `spec/passed.txt` alone: the base's floor
/// named `kept` and `gone`, and the floor now names neither, while
/// `spec/vectors/` holds `kept`, unchanged, and no vector `gone`, which the
/// change does not delete. The replayer finds nothing.
///
/// Expected behavior:
/// - `verify --base main` exits 1, with one finding, whole, at the floor's
///   line 1: `kept`, named at the base and no longer, while its vector holds
///   it;
/// - `gone`, whose vector the base did not hold, gives none.
#[test]
fn a_floor_that_drops_a_name_while_its_vector_is_recorded_is_a_finding() {
    let fake = changed("M\0spec/passed.txt\0")
        .answering("-- spec/passed.txt", exits(0, "spec/passed.txt\0"))
        .answering(":./spec/passed.txt", exits(0, &floor(&["gone", "kept"])))
        .with_file("/r/spec/passed.txt", &floor(&[]))
        .with_file("/r/spec/vectors/kept.jsonl", "");

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[replay] spec/passed.txt:1: The vector `kept` was named at the base, and the file names it no longer, while `spec/vectors/kept.jsonl` still holds it. — fix: Name it again: a vector that passed stays passed, and its pass leaves the file only when no vector holds its steps.",
        ]
    );
}

/// A floor that drops a name with its vector, retired with a trailer that names its test or
/// renamed in the change, breaks nothing.
///
/// Scenario: in git, against a base whose floor named `a` and `b`, a table of
/// two changes to `spec/vectors/` and `spec/passed.txt`: `b` retired, its
/// vector removed and the floor naming `a` alone, in a branch whose commit
/// carries a `Test-Change` trailer that names the test of `b` with a reason;
/// and `b` recorded again as `b2`, the floor naming `a` and `b2`. What varies
/// is the change; the replayer finds nothing.
///
/// Expected behavior:
/// - each change exits 0 under `verify --base main`, with no finding.
#[test]
fn a_floor_that_drops_a_name_with_its_vector_retired_or_renamed_breaks_nothing() {
    let text = vector("b", "take");
    let retired: (&str, &[(&str, &str)], String) = (
        "D\0spec/vectors/b.jsonl\0M\0spec/passed.txt\0",
        &[("a", "rule")],
        format!("Test-Change: {TEST} the scenario is gone from the model\n"),
    );
    let renamed: (&str, &[(&str, &str)], String) = (
        "D\0spec/vectors/b.jsonl\0A\0spec/vectors/b2.jsonl\0M\0spec/passed.txt\0",
        &[("a", "rule"), ("b2", "take")],
        String::new(),
    );

    for (tracked, now, trailers) in [retired, renamed] {
        let names: Vec<&str> = now.iter().map(|(name, _)| *name).collect();
        let fake = now.iter().fold(
            changed(tracked)
                .answering("-- spec/passed.txt", exits(0, "spec/passed.txt\0"))
                .answering(":./spec/passed.txt", exits(0, &floor(&["a", "b"])))
                .answering(
                    "ls-tree -l",
                    exits(
                        0,
                        &format!(
                            "100644 blob 0000000000000000000000000000000000000000 {}\tspec/vectors/b.jsonl\0",
                            text.len()
                        ),
                    ),
                )
                .answering(":./spec/vectors/", exits(0, &text))
                .answering("trailers:key=", exits(0, &trailers))
                .with_file("/r/spec/passed.txt", &floor(&names)),
            |fake, (name, act)| {
                fake.with_file(&format!("/r/spec/vectors/{name}.jsonl"), &vector(name, act))
            },
        );

        let run = run("verify --base main", &fake);

        assert_eq!(run.exit, Exit::Clean, "{tracked:?}");
        assert_eq!(run.out, Vec::<String>::new(), "{tracked:?}");
    }
}

/// A floor that follows a vector recorded again under another name, or names more, breaks
/// nothing.
///
/// Scenario: against a base whose floor named `a` and `b`, a change that records `b` again as
/// `b2`, after which `spec/vectors/` holds `a`, `b2` and `c`; a table of floors: one that names
/// `a` and `b2`; and one that names `a`, `b2` and `c`. What varies is the floor.
///
/// Expected behavior:
/// - neither gives a finding.
#[test]
fn a_floor_that_follows_a_vector_recorded_again_under_another_name_or_names_more_breaks_nothing() {
    let set = |names: &[&str]| -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    };
    let recorded = |vectors: &[(&str, &str)]| -> BTreeMap<String, Recorded> {
        vectors
            .iter()
            .map(|(name, act)| ((*name).to_owned(), steps::recorded(&vector(name, act))))
            .collect()
    };
    let floor_then = set(&["a", "b"]);
    let changed = set(&["b", "b2"]);
    let then = recorded(&[("b", "take")]);
    let now = recorded(&[("a", "rule"), ("b2", "take"), ("c", "send")]);

    for floor_now in [set(&["a", "b2"]), set(&["a", "b2", "c"])] {
        let sides = judged::Sides {
            floor_then: &floor_then,
            floor_now: &floor_now,
            changed: &changed,
            then: &then,
            now: &now,
        };

        assert_eq!(judged::judge(&sides, &[]).findings, [], "{floor_now:?}");
    }
}

/// The counts of the replayer's summary are read from its notes, and nothing else is.
///
/// Scenario: the replayer's standard error with its summary after a line of
/// another kind, and a standard error that holds no summary.
///
/// Expected behavior:
/// - the first gives `6 vectors: 2 passed, 1 failed and 3 out of scope`;
/// - the second gives none.
#[test]
fn the_counts_of_the_replayer_s_summary_are_read_from_its_notes_and_nothing_else_is() {
    let stderr = "warning: something\nnote: 6 vectors, 14 steps: 2 passed, 1 failed, 3 out of scope\nnote: out of scope: 3 vectors at the first input or read not built: act rule\n";

    assert_eq!(
        replay::counts(stderr).as_deref(),
        Some("6 vectors: 2 passed, 1 failed and 3 out of scope")
    );
    assert_eq!(replay::counts("tool `replay` failed: no\n"), None);
}
