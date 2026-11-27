// SPDX-License-Identifier: Apache-2.0
//! The floor of the stage `replay` held against the change's base by each vector's steps: a pass
//! never moves to a name the floor does not hold, and one that ends is a finding unless the name
//! stays held to its steps recorded again in place, or a `Test-Change` trailer names its test.
//! Each case is a change made by hand to a small kit, as `verify --base main` reads it from git
//! and from the tree; the replayer finds nothing, so that every finding is the base's.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, run, tool_lines};

/// The model's test the vectors here are recorded from, as a vector's head names it.
pub const SCENARIO: &str = "tests/test_rows.py::test_every_row[edit]";

/// That test as a `Test-Change` trailer names it, by its function, which answers every case.
pub const TEST: &str = "models/reference/tests/test_rows.py::test_every_row";

/// That test's case as a `Test-Change` trailer names it, which answers that case alone.
pub const CASE: &str = "models/reference/tests/test_rows.py::test_every_row[edit]";

/// What the replayer printed on standard error in a real run over the kit, held to the floor: its
/// summary, and the first line of what was out of scope.
const SUMMARY: &str = "note: 2224 vectors, 6956 steps: 463 passed, 0 failed, 1761 out of scope\nnote: out of scope: 708 vectors at the first input or read not built: act rule: the field `statement`\n";

/// The text of a vector named `name`, recorded from [`SCENARIO`], whose steps are the acts of
/// `acts`, joined by `+`.
#[must_use]
pub fn vector(name: &str, acts: &str) -> String {
    let head = format!("{{\"vector\":\"{name}\",\"scenario\":\"{SCENARIO}\",\"settings\":{{}}}}\n");
    let steps: Vec<String> = acts
        .split('+')
        .enumerate()
        .map(|(at, act)| {
            format!(
                "{{\"step\":{},\"do\":\"act\",\"act\":\"{act}\",\"expect\":{{\"outcome\":\"admitted\"}}}}\n",
                at + 1
            )
        })
        .collect();
    head + &steps.concat()
}

/// A floor whose names are `names`, under a line of comment.
fn floor(names: &[&str]) -> String {
    let mut text = "# The vectors of `vectors/` that pass.\n".to_owned();
    for name in names {
        text.push_str(name);
        text.push('\n');
    }
    text
}

/// A change and the kit on each side of it.
struct Kit<'a> {
    /// The changed set, as `git diff --name-status -z` gives it.
    tracked: &'a str,
    /// The floor at the base.
    floor_then: &'a [&'a str],
    /// Each vector the change modifies or deletes, by name, with the act of its step at the base.
    then: &'a [(&'a str, &'a str)],
    /// The floor now.
    floor_now: &'a [&'a str],
    /// Each vector of the kit now, by name, with the act of its step.
    now: &'a [(&'a str, &'a str)],
    /// What `git log` prints of the branch's trailers.
    trailers: &'a str,
}

/// The tree in git with `kit`'s change against `main`.
fn fake(kit: &Kit<'_>) -> Fake {
    let tree: Vec<String> = kit
        .then
        .iter()
        .map(|(name, act)| {
            format!(
                "100644 blob 0000000000000000000000000000000000000000 {:>7}\tspec/vectors/{name}.jsonl\0",
                vector(name, act).len()
            )
        })
        .collect();
    let tree = tree.concat();
    let shown: String = kit
        .then
        .iter()
        .map(|(name, act)| vector(name, act))
        .collect();
    let fake = Fake::clean()
        .in_git(kit.tracked, "")
        .answering("-- spec/passed.txt", exits(0, "spec/passed.txt\0"))
        .answering(":./spec/passed.txt", exits(0, &floor(kit.floor_then)))
        .answering("ls-tree -l", exits(0, &tree))
        .answering(":./spec/vectors/", exits(0, &shown))
        .answering("trailers:key=", exits(0, kit.trailers))
        .with_file("/r/spec/passed.txt", &floor(kit.floor_now));
    kit.now.iter().fold(fake, |fake, (name, act)| {
        fake.with_file(&format!("/r/spec/vectors/{name}.jsonl"), &vector(name, act))
    })
}

/// One case of a table: the status of `x` in the changed set, the floor now, the kit now, the
/// trailers and what the note says.
type Case<'a> = (
    &'a str,
    &'a [&'a str],
    &'a [(&'a str, &'a str)],
    &'a str,
    &'a str,
);

/// The stage's note once it has run, with `findings` finding(s) and no failed tool, and said
/// `said` of the floor.
fn note(findings: usize, said: &str) -> String {
    format!("note: `replay` ran in 0.00 s, with {findings} finding(s) and 0 failed tool(s). {said}")
}

/// A pass recorded again under a name the floor does not name is a finding that names both.
///
/// Scenario: in git, against a base whose floor named `a` and `x`, a change that deletes
/// `spec/vectors/x.jsonl`, records its steps again as `x2`, and names `a` alone on the floor, as
/// a change would whose kernel no longer passes `x` and that renames it in the same stroke.
///
/// Expected behavior:
/// - `verify --base main` exits 1, with one finding, whole, at the floor's line 1: `x` was named
///   at the base, and its steps are now `x2`'s, which the file does not name; the fix names it
///   and mends the kernel.
#[test]
fn a_pass_recorded_again_under_a_name_the_floor_does_not_name_is_a_finding_that_names_both() {
    let fake = fake(&Kit {
        tracked: "M\0spec/passed.txt\0D\0spec/vectors/x.jsonl\0A\0spec/vectors/x2.jsonl\0",
        floor_then: &["a", "x"],
        then: &[("x", "take")],
        floor_now: &["a"],
        now: &[("a", "rule"), ("x2", "take")],
        trailers: "",
    });

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[replay] spec/passed.txt:1: The vector `x` was named at the base, and its steps are now recorded as `x2`, which the file does not name. — fix: Name it in the file, and mend the kernel where it does not pass: a vector that passed stays passed, under whatever name it is recorded."
        ]
    );
}

/// A renumbering that moves a pass under a name the floor does not name is a finding, though no
/// name left the floor.
///
/// Scenario: in git, against a base whose floor named `t.1` of a test that recorded `t.1` and
/// `t.2`, a change that adds a scenario first: `t.1` now holds new steps, `t.2` the steps of
/// `t.1` and `t.3` those of `t.2`; the floor still names `t.1`, and nothing more.
///
/// Expected behavior:
/// - `verify --base main` exits 1, with one finding, whole: `t.1` was named at the base, and its
///   steps are now `t.2`'s, which the file does not name.
#[test]
fn a_renumbering_that_moves_a_pass_under_a_name_the_floor_does_not_name_is_a_finding() {
    let fake = fake(&Kit {
        tracked: "M\0spec/vectors/t.1.jsonl\0M\0spec/vectors/t.2.jsonl\0A\0spec/vectors/t.3.jsonl\0",
        floor_then: &["t.1"],
        then: &[("t.1", "take"), ("t.2", "send")],
        floor_now: &["t.1"],
        now: &[("t.1", "rule"), ("t.2", "take"), ("t.3", "send")],
        trailers: "",
    });

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[replay] spec/passed.txt:1: The vector `t.1` was named at the base, and its steps are now recorded as `t.2`, which the file does not name. — fix: Name it in the file, and mend the kernel where it does not pass: a vector that passed stays passed, under whatever name it is recorded."
        ]
    );
}

/// A test whose vectors rotate with one step changed ends a pass under a name that never left
/// the floor, and that is a finding.
///
/// Scenario: in git, against a base whose floor named `t.1`, `t.2` and `t.3`, a change after
/// which `t.1` holds the steps of `t.2`, `t.2` those of `t.3`, and `t.3` those of `t.1` with its
/// act changed; the floor names `t.1` and `t.2`, and no commit carries a trailer.
///
/// Expected behavior:
/// - `verify --base main` exits 1, with one finding, whole: `t.1`, whose steps no vector holds,
///   while its file holds steps that another vector held at the base; it names the test and the
///   trailer that would answer;
/// - `t.2` and `t.3`, whose steps named vectors hold, give none, and the note says where the
///   steps of `t.3`, which left, went.
#[test]
fn a_test_whose_vectors_rotate_with_one_step_changed_ends_a_pass_under_a_name_that_stayed() {
    let fake = fake(&Kit {
        tracked: "M\0spec/passed.txt\0M\0spec/vectors/t.1.jsonl\0M\0spec/vectors/t.2.jsonl\0M\0spec/vectors/t.3.jsonl\0",
        floor_then: &["t.1", "t.2", "t.3"],
        then: &[("t.1", "take"), ("t.2", "send"), ("t.3", "ask")],
        floor_now: &["t.1", "t.2"],
        now: &[("t.1", "send"), ("t.2", "ask"), ("t.3", "witness")],
        trailers: "",
    });

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [format!(
            "[replay] spec/passed.txt:1: The vector `t.1` was named at the base, and no vector holds its steps now: `spec/vectors/t.1.jsonl` holds steps that another vector held at the base; its test is `{CASE}`, and no commit of the branch carries a `Test-Change` trailer that names it. — fix: Keep its steps under a name the file names, or add the trailer `Test-Change: {CASE} <reason>` to the last paragraph of a commit's message on the branch, saying why the pass ends."
        )]
    );
    assert!(run.err.contains(&note(
        1,
        "`t.3` left `spec/passed.txt`, and `t.2`, which it names, holds its steps."
    )));
}

/// A pass that ends with no trailer that names its test, or with one that names another test
/// or gives no reason, is a finding, whether its file is gone or recorded again in place.
///
/// Scenario: in git, against a base whose floor named `a` and `x`, a table of changes after
/// which no vector holds the steps of `x` and the floor names `a` alone: `x` deleted, with no
/// trailer; `x` deleted, with a trailer that names another test, and with one that names
/// another case of its test, `test_every_row[view]`; `x` deleted, with a trailer
/// that names its test and gives no reason; and `x` recorded again in its place with another
/// act, with no trailer. What varies is the change and the trailers.
///
/// Expected behavior:
/// - each exits 1 under `verify --base main`, with one finding, whole, that says why no vector
///   holds the steps of `x`, names its test and what the trailers lack, and gives the fix.
#[test]
fn a_pass_that_ends_with_no_trailer_that_names_its_test_is_a_finding() {
    let gone = "its file is gone";
    let none = "no commit of the branch carries a `Test-Change` trailer that names it";
    let keep = format!(
        "Keep its steps under a name the file names, or add the trailer `Test-Change: {CASE} <reason>` to the last paragraph of a commit's message on the branch, saying why the pass ends"
    );
    let cases = [
        ("D", "", gone, none, keep.clone()),
        (
            "D",
            "Test-Change: models/reference/tests/test_rows.py::test_other the test moved\n",
            gone,
            none,
            keep.clone(),
        ),
        (
            "D",
            "Test-Change: models/reference/tests/test_rows.py::test_every_row[view] the row moved\n",
            gone,
            none,
            keep.clone(),
        ),
        (
            "D",
            "Test-Change: models/reference/tests/test_rows.py::test_every_row\n",
            gone,
            "the `Test-Change` trailer that names it gives no reason",
            keep,
        ),
        (
            "M",
            "",
            "it was recorded again in its place with other steps, and the file names it no longer",
            none,
            format!(
                "Name it again, so that it is held to its new steps, or add the trailer `Test-Change: {CASE} <reason>` to the last paragraph of a commit's message on the branch, saying why the pass ends"
            ),
        ),
    ];

    for (status, trailers, why, lacks, fix) in cases {
        let now: &[(&str, &str)] = if status == "D" {
            &[("a", "rule")]
        } else {
            &[("a", "rule"), ("x", "send")]
        };
        let fake = fake(&Kit {
            tracked: &format!("M\0spec/passed.txt\0{status}\0spec/vectors/x.jsonl\0"),
            floor_then: &["a", "x"],
            then: &[("x", "take")],
            floor_now: &["a"],
            now,
            trailers,
        });

        let run = run("verify --base main", &fake);

        assert_eq!(run.exit, Exit::Findings, "{status} {trailers}");
        assert_eq!(
            run.out,
            [format!(
                "[replay] spec/passed.txt:1: The vector `x` was named at the base, and no vector holds its steps now: {why}; its test is `{CASE}`, and {lacks}. — fix: {fix}."
            )],
            "{status} {trailers}"
        );
    }
}

/// A name dropped while a vector still holds its steps is a finding, whatever trailer names its
/// test.
///
/// Scenario: in git, against a base whose floor named `a` and `x`, a change to the floor alone
/// that names `a`, while `spec/vectors/x.jsonl` is unchanged, in a branch whose commit carries a
/// `Test-Change` trailer that names the test of `x` with a reason.
///
/// Expected behavior:
/// - `verify --base main` exits 1, with one finding, whole: `x`, named at the base, and its
///   vector still holds it; the trailer answers nothing.
#[test]
fn a_name_dropped_while_a_vector_still_holds_its_steps_is_a_finding_whatever_trailer_names_its_test()
 {
    let fake = fake(&Kit {
        tracked: "M\0spec/passed.txt\0",
        floor_then: &["a", "x"],
        then: &[],
        floor_now: &["a"],
        now: &[("a", "rule"), ("x", "take")],
        trailers: &format!("Test-Change: {TEST} the row is gone from the text\n"),
    });

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[replay] spec/passed.txt:1: The vector `x` was named at the base, and the file names it no longer, while `spec/vectors/x.jsonl` still holds it. — fix: Name it again: a vector that passed stays passed, and its pass leaves the file only when no vector holds its steps."
        ]
    );
}

/// A pass renamed or renumbered under a name the floor names breaks nothing, and the note says
/// where it went.
///
/// Scenario: in git, a table of two changes: against a base whose floor named `a` and `x`, `x`
/// deleted and recorded again as `x2`, which the floor names with `a`; and against a base whose
/// floor named `t.1`, a scenario added first to its test, so that `t.1` holds new steps and is
/// no longer named, `t.2` holds the steps of `t.1` and is named, and `t.3` those of `t.2`. What
/// varies is the change.
///
/// Expected behavior:
/// - each exits 0 under `verify --base main`, with no finding;
/// - each note says that the name left `spec/passed.txt` and which named vector holds its steps.
#[test]
fn a_pass_renamed_or_renumbered_under_a_name_the_floor_names_breaks_nothing_and_the_note_says_where()
 {
    let renamed = fake(&Kit {
        tracked: "M\0spec/passed.txt\0D\0spec/vectors/x.jsonl\0A\0spec/vectors/x2.jsonl\0",
        floor_then: &["a", "x"],
        then: &[("x", "take")],
        floor_now: &["a", "x2"],
        now: &[("a", "rule"), ("x2", "take")],
        trailers: "",
    });
    let renumbered = fake(&Kit {
        tracked: "M\0spec/passed.txt\0M\0spec/vectors/t.1.jsonl\0M\0spec/vectors/t.2.jsonl\0A\0spec/vectors/t.3.jsonl\0",
        floor_then: &["t.1"],
        then: &[("t.1", "take"), ("t.2", "send")],
        floor_now: &["t.2"],
        now: &[("t.1", "rule"), ("t.2", "take"), ("t.3", "send")],
        trailers: "",
    });

    for (fake, said) in [
        (
            renamed,
            "`x` left `spec/passed.txt`, and `x2`, which it names, holds its steps.",
        ),
        (
            renumbered,
            "`t.1` left `spec/passed.txt`, and `t.2`, which it names, holds its steps.",
        ),
    ] {
        let run = run("verify --base main", &fake);

        assert_eq!(run.exit, Exit::Clean, "{said}");
        assert_eq!(run.out, Vec::<String>::new(), "{said}");
        assert!(run.err.contains(&note(0, said)), "{said}");
    }
}

/// A pass that ends breaks nothing where its name stays held to its steps recorded again in
/// place, or where a trailer names its test or that case of it with a reason, and the note
/// says which.
///
/// Scenario: in git, against a base whose floor named `a` and `x`, a table of changes after
/// which no vector holds the steps of `x`: `x` recorded again in its place with another act and
/// still named, with no trailer; `x` recorded again in its place and no longer named, with a
/// trailer that names its test by its function; and `x` deleted, with a trailer that names its
/// case, `test_every_row[edit]`. What varies is the change, the floor and the trailers.
///
/// Expected behavior:
/// - each exits 0 under `verify --base main`, with no finding;
/// - the first notes that `x` was recorded again in its place and is held to those steps; each
///   of the other two notes that the pass of `x` ended and that a trailer naming its test
///   answers it.
#[test]
fn a_pass_that_ends_breaks_nothing_held_in_place_or_answered_by_a_trailer_that_names_its_test() {
    let function = format!("Test-Change: {TEST} the row is gone from the text\n");
    let case = format!("Test-Change: {CASE} the row is gone from the text\n");
    let answered = format!(
        "The pass of `x` ended, which a `Test-Change` trailer that names its test `{CASE}` answers: no vector holds its steps."
    );
    let held = "`x` was recorded again in its place with other steps, and `spec/passed.txt` names it, so it is held to those steps.".to_owned();
    let in_place: &[(&str, &str)] = &[("a", "rule"), ("x", "send")];
    let cases: [Case<'_>; 3] = [
        ("M", &["a", "x"], in_place, "", &held),
        ("M", &["a"], in_place, &function, &answered),
        ("D", &["a"], &[("a", "rule")], &case, &answered),
    ];

    for (status, floor_now, now, trailers, said) in cases {
        let fake = fake(&Kit {
            tracked: &format!("M\0spec/passed.txt\0{status}\0spec/vectors/x.jsonl\0"),
            floor_then: &["a", "x"],
            then: &[("x", "take")],
            floor_now,
            now,
            trailers,
        });

        let run = run("verify --base main", &fake);

        assert_eq!(run.exit, Exit::Clean, "{status} {floor_now:?}");
        assert_eq!(run.out, Vec::<String>::new(), "{status} {floor_now:?}");
        assert!(run.err.contains(&note(0, said)), "{status} {floor_now:?}");
    }
}

/// A vector split or cut short in its place, and still named, is held to its steps now, and the
/// note names it.
///
/// Scenario: in git, against a base whose floor named `t`, whose steps were a take then a send,
/// a table of two changes: `t` recorded again with the take alone and a new `t2`, which the
/// floor does not name, with the send; and `t` cut short to the take alone. The floor still
/// names `t`; no commit carries a trailer. What varies is the change.
///
/// Expected behavior:
/// - each exits 0 under `verify --base main`, with no finding;
/// - each notes that `t` was recorded again in its place and is held to those steps.
#[test]
fn a_vector_split_or_cut_short_in_its_place_is_held_to_its_steps_now_and_the_note_names_it() {
    let split: (&str, &[(&str, &str)]) = (
        "M\0spec/vectors/t.jsonl\0A\0spec/vectors/t2.jsonl\0",
        &[("t", "take"), ("t2", "send")],
    );
    let cut: (&str, &[(&str, &str)]) = ("M\0spec/vectors/t.jsonl\0", &[("t", "take")]);

    for (tracked, now) in [split, cut] {
        let fake = fake(&Kit {
            tracked,
            floor_then: &["t"],
            then: &[("t", "take+send")],
            floor_now: &["t"],
            now,
            trailers: "",
        });

        let run = run("verify --base main", &fake);

        assert_eq!(run.exit, Exit::Clean, "{tracked:?}");
        assert_eq!(run.out, Vec::<String>::new(), "{tracked:?}");
        assert!(
            run.err.contains(&note(
                0,
                "`t` was recorded again in its place with other steps, and `spec/passed.txt` names it, so it is held to those steps."
            )),
            "{tracked:?}"
        );
    }
}

/// A change that touches no vector the floor named, and drops no name, reads no vector at the
/// base.
///
/// Scenario: in git, against a base whose floor named `a`, a change that records again `b`,
/// which the floor does not name, and adds `c`; the floor still names `a`.
///
/// Expected behavior:
/// - `verify --base main` exits 0, with no finding;
/// - it ran no `git ls-tree -l` and showed no vector at the base.
#[test]
fn a_change_that_touches_no_vector_the_floor_named_reads_no_vector_at_the_base() {
    let fake = fake(&Kit {
        tracked: "M\0spec/vectors/b.jsonl\0A\0spec/vectors/c.jsonl\0",
        floor_then: &["a"],
        then: &[("b", "take")],
        floor_now: &["a"],
        now: &[("a", "rule"), ("b", "send"), ("c", "ask")],
        trailers: "",
    });

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(!fake.ran("ls-tree -l"));
    assert!(!fake.ran(":./spec/vectors/"));
}

/// The vectors a judged change modifies or deletes are read at the base in one listing and one
/// showing, and no other vector of the base is.
///
/// Scenario: in git, against a base whose floor named `a` and `x`, the change of the first test
/// here: `x` deleted and recorded again as `x2`, with `a` alone on the floor; `a` is unchanged.
///
/// Expected behavior:
/// - the one `git ls-tree -l` lists the two changed vectors at the base, whole;
/// - the one `git show` shows `x`, the one the base held, whole.
#[test]
fn the_vectors_a_judged_change_modifies_or_deletes_are_read_at_the_base_in_one_listing_and_one_showing()
 {
    let fake = fake(&Kit {
        tracked: "M\0spec/passed.txt\0D\0spec/vectors/x.jsonl\0A\0spec/vectors/x2.jsonl\0",
        floor_then: &["a", "x"],
        then: &[("x", "take")],
        floor_now: &["a"],
        now: &[("a", "rule"), ("x2", "take")],
        trailers: "",
    });

    run("verify --base main", &fake);

    assert_eq!(
        fake.lines("ls-tree -l"),
        ["git ls-tree -l -z 0123456789ab -- spec/vectors/x.jsonl spec/vectors/x2.jsonl"]
    );
    assert_eq!(
        fake.lines(":./spec/vectors/"),
        ["git show 0123456789ab:./spec/vectors/x.jsonl"]
    );
}

/// A showing shorter than the sizes its listing gave is git's failure, and never a vector cut
/// short.
///
/// Scenario: in git, the change of the first test here, `x` deleted and recorded again as `x2`
/// with `a` alone on the floor, where `git show` prints 3 bytes for `x` at the base and
/// `git ls-tree -l` gave it more.
///
/// Expected behavior:
/// - `verify --base main` exits 2, with no finding;
/// - its tool lines hold git's failure, whole: the bytes printed, the file the sizes run past,
///   and the command that shows that file.
#[test]
fn a_showing_shorter_than_the_sizes_its_listing_gave_is_git_s_failure_and_never_a_vector_cut_short()
{
    let fake = fake(&Kit {
        tracked: "M\0spec/passed.txt\0D\0spec/vectors/x.jsonl\0A\0spec/vectors/x2.jsonl\0",
        floor_then: &["a", "x"],
        then: &[("x", "take")],
        floor_now: &["a"],
        now: &[("a", "rule"), ("x2", "take")],
        trailers: "",
    })
    .answering(":./spec/vectors/", exits(0, "cut"));

    let run = run("verify --base main", &fake);

    assert_eq!((run.exit, run.out.as_slice()), (Exit::ToolFailed, &[][..]));
    assert!(
        tool_lines(&run.err).contains(&"tool `git` failed: `git show` printed 3 bytes of the files at `0123456789ab`, fewer than `git ls-tree -l` gives them, `spec/vectors/x.jsonl` among them. — fix: Run `git show 0123456789ab:./spec/vectors/x.jsonl` in the repository to read the file, and correct what stops it."),
        "{:?}",
        run.err
    );
}

/// The stage's note gives the replayer's counts and then each note on the floor, in one line.
///
/// Scenario: in git, against a base whose floor named `a`, `t`, `u` and `x`, where `t` and `u`
/// both held a take then a send, a change that cuts `t` short to the take in its place, deletes
/// `x` and records its steps again as `x2`; the floor names `a`, `t`, `u` and `x2`. The replayer
/// finds nothing, and prints its summary as it did in a real run over the kit.
///
/// Expected behavior:
/// - `verify --base main` exits 0, with no finding;
/// - the stage's note is one line, whole: the replayer's counts; then that `t` was recorded
///   again in its place and is held to those steps, though `u`, which the floor names, still
///   holds the steps it had; then that `x` left the floor and that `x2` holds its steps.
#[test]
fn the_stage_s_note_gives_the_replayer_s_counts_and_then_each_note_on_the_floor() {
    let fake = fake(&Kit {
        tracked: "M\0spec/passed.txt\0M\0spec/vectors/t.jsonl\0D\0spec/vectors/x.jsonl\0A\0spec/vectors/x2.jsonl\0",
        floor_then: &["a", "t", "u", "x"],
        then: &[("t", "take+send"), ("x", "ask")],
        floor_now: &["a", "t", "u", "x2"],
        now: &[
            ("a", "rule"),
            ("t", "take"),
            ("u", "take+send"),
            ("x2", "ask"),
        ],
        trailers: "",
    })
    .answering(
        "cargo run --quiet -p replay",
        Answer::Exits(0, String::new(), SUMMARY.to_owned()),
    );

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, Vec::<String>::new());
    assert!(
        run.err.contains(&note(
            0,
            "It replayed 2224 vectors: 463 passed, 0 failed and 1761 out of scope, against the kernel's driver; a vector out of scope is no finding unless `spec/passed.txt` names it. `t` was recorded again in its place with other steps, and `spec/passed.txt` names it, so it is held to those steps. `x` left `spec/passed.txt`, and `x2`, which it names, holds its steps."
        )),
        "{:?}",
        run.err
    );
}
