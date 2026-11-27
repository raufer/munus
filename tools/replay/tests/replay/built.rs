// SPDX-License-Identifier: Apache-2.0
//! The built replayer held to a floor: the program cargo built for these tests, run in a folder
//! of its own under the system's temporary folder, on a kit of two vectors of the kit that pass
//! against the kernel's driver, with the floor `spec/passed.txt` beside its `spec/vectors/`. What
//! is held here is the wiring of `main.rs`: the kit it lists and passes to the floor, and the
//! floor's findings it prints.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use replay::floor::HEADER;

/// The name of a vector of the kit that passes against the kernel's driver.
const A: &str = "test_budgets__test_a_budget_on_a_joined_message_is_refused";

/// The name of another.
const B: &str =
    "test_budgets__test_a_cost_on_a_task_with_no_budgeted_task_above_counts_against_no_budget";

/// The text of [`A`].
const A_TEXT: &str = include_str!(
    "../../../../spec/vectors/test_budgets__test_a_budget_on_a_joined_message_is_refused.jsonl"
);

/// The text of [`B`].
const B_TEXT: &str = include_str!(
    "../../../../spec/vectors/test_budgets__test_a_cost_on_a_task_with_no_budgeted_task_above_counts_against_no_budget.jsonl"
);

/// A folder of its own for the test `name`, holding the kit of [`A`] and [`B`] under
/// `spec/vectors/` and a floor at `spec/passed.txt` that names `names`; the folder is made anew.
fn folder(name: &str, names: &[&str]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("replay-built-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let made = std::fs::create_dir_all(root.join("spec/vectors"))
        .and_then(|()| std::fs::write(root.join(format!("spec/vectors/{A}.jsonl")), A_TEXT))
        .and_then(|()| std::fs::write(root.join(format!("spec/vectors/{B}.jsonl")), B_TEXT))
        .and_then(|()| std::fs::write(root.join("spec/passed.txt"), floor(names)));
    assert!(made.is_ok(), "{made:?}");
    root
}

/// A floor that names `names`, under the header the replayer writes.
fn floor(names: &[&str]) -> String {
    let mut text = HEADER.to_owned();
    for name in names {
        text.push_str(name);
        text.push('\n');
    }
    text
}

/// Runs the built replayer in `root` with `args`.
fn replay(root: &Path, args: &[&str]) -> Output {
    let ran = Command::new(env!("CARGO_BIN_EXE_replay"))
        .args(args)
        .current_dir(root)
        .output();
    assert!(ran.is_ok(), "{ran:?}");
    ran.unwrap_or_else(|_| Output {
        status: std::process::ExitStatus::default(),
        stdout: Vec::new(),
        stderr: Vec::new(),
    })
}

/// The text a stream held.
fn text(stream: &[u8]) -> String {
    String::from_utf8_lossy(stream).into_owned()
}

/// The floor's text in `root`.
fn read(root: &Path) -> String {
    std::fs::read_to_string(root.join("spec/passed.txt")).unwrap_or_default()
}

/// The path of [`A`] in the kit, from the root.
fn path_of_a() -> String {
    format!("spec/vectors/{A}.jsonl")
}

/// A write over one vector of the kit keeps every name of the kit, and drops none.
///
/// Scenario: the built replayer, in a folder whose kit holds `A` and `B` and whose floor names
/// both, writes the floor over `A` alone.
///
/// Expected behavior:
/// - it exits 0;
/// - the floor still names `A` and `B`, under the header;
/// - its standard error holds no note that the floor no longer names a name.
#[test]
fn a_write_over_one_vector_keeps_every_name_of_the_kit_and_drops_none() {
    let root = folder("keeps", &[A, B]);

    let ran = replay(&root, &["--write", "spec/passed.txt", &path_of_a()]);

    assert_eq!(ran.status.code(), Some(0), "{}", text(&ran.stderr));
    assert_eq!(read(&root), floor(&[A, B]));
    assert!(!text(&ran.stderr).contains("no longer names"));
    let _ = std::fs::remove_dir_all(&root);
}

/// A write drops a name the kit has no file for, and names it, in text and as JSON.
///
/// Scenario: the built replayer, in a folder whose kit holds `A` and `B` and whose floor names
/// both and `gone`, writes the floor over `A` alone; then, with `gone` named again, writes it
/// with `--format json`.
///
/// Expected behavior:
/// - each exits 0, and the floor then names `A` and `B` alone;
/// - in text, standard error holds the note, whole, that `spec/passed.txt` no longer names
///   `gone` and that `spec/vectors` holds no vector of that name;
/// - as JSON, standard error holds the same note as one line `{"note": …}`.
#[test]
fn a_write_drops_and_names_a_name_the_kit_has_no_file_for_in_text_and_as_json() {
    let root = folder("drops", &[A, B, "gone"]);
    let said =
        "`spec/passed.txt` no longer names `gone`: `spec/vectors` holds no vector of that name.";

    let in_text = replay(&root, &["--write", "spec/passed.txt", &path_of_a()]);
    let after_text = read(&root);
    let _ = std::fs::write(root.join("spec/passed.txt"), floor(&[A, B, "gone"]));
    let as_json = replay(
        &root,
        &[
            "--format",
            "json",
            "--write",
            "spec/passed.txt",
            &path_of_a(),
        ],
    );

    assert_eq!(in_text.status.code(), Some(0));
    assert_eq!(as_json.status.code(), Some(0));
    assert_eq!(after_text, floor(&[A, B]));
    assert_eq!(read(&root), floor(&[A, B]));
    assert!(
        text(&in_text.stderr)
            .lines()
            .any(|line| line == format!("note: {said}"))
    );
    assert!(
        text(&as_json.stderr)
            .lines()
            .any(|line| serde_json::from_str::<serde_json::Value>(line).ok()
                == Some(serde_json::json!({ "note": said })))
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// A run held to the floor over one vector finds no other name of no vector.
///
/// Scenario: the built replayer, in a folder whose kit holds `A` and `B` and whose floor names
/// both, holds a run of `A` alone to the floor.
///
/// Expected behavior:
/// - it exits 0, with nothing on standard output.
#[test]
fn a_run_held_to_the_floor_over_one_vector_finds_no_other_name_of_no_vector() {
    let root = folder("passed", &[A, B]);

    let ran = replay(&root, &["--passed", "spec/passed.txt", &path_of_a()]);

    assert_eq!(ran.status.code(), Some(0), "{}", text(&ran.stdout));
    assert_eq!(text(&ran.stdout), "");
    let _ = std::fs::remove_dir_all(&root);
}

/// A run held to the floor over the kit's folder prints the finding of a vector that passes
/// unnamed, and exits 1.
///
/// Scenario: the built replayer, in a folder whose kit holds `A` and `B`, both of which pass, and
/// whose floor names `A` alone, holds a run of the folder `spec/vectors` to the floor, in text.
///
/// Expected behavior:
/// - it exits 1;
/// - its standard output is one line, whole: the finding at the floor's line 1 that `B` passes
///   and that the file does not name it, whose fix writes the file over the kit's folder.
#[test]
fn a_run_held_to_the_floor_over_the_kit_s_folder_prints_the_finding_of_a_vector_that_passes_unnamed()
 {
    let root = folder("unnamed", &[A]);

    let ran = replay(&root, &["--passed", "spec/passed.txt", "spec/vectors"]);

    assert_eq!(ran.status.code(), Some(1), "{}", text(&ran.stderr));
    assert_eq!(
        text(&ran.stdout),
        format!(
            "[replay] spec/passed.txt:1: The vector `{B}` passes, and the file does not name it. — fix: Run `cargo run -q -p replay -- --write spec/passed.txt spec/vectors`, and commit what it writes.\n"
        )
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// A floor with no kit beside it, and a vector from outside the kit, are each the use error,
/// exit 2, under either flag.
///
/// Scenario: the built replayer, in a folder whose kit holds `A` and `B` beside
/// `spec/passed.txt`, and which holds `lone/passed.txt` with no `lone/vectors/` and a copy of
/// `A` at `elsewhere/`: a table of runs: `--passed` and `--write` held to `lone/passed.txt`, and
/// `--passed` and `--write` held to `spec/passed.txt` over the copy. What varies is the run.
///
/// Expected behavior:
/// - each exits 2;
/// - each says on standard error, whole, that the tool failed and why: the kit's folder
///   `lone/vectors` is no folder, or the flag takes only vectors of the kit and was given the
///   copy.
#[test]
fn a_floor_with_no_kit_beside_it_and_a_vector_from_outside_the_kit_are_each_the_use_error() {
    let root = folder("refused", &[A, B]);
    let copy = format!("elsewhere/{A}.jsonl");
    let made = std::fs::create_dir_all(root.join("lone"))
        .and_then(|()| std::fs::create_dir_all(root.join("elsewhere")))
        .and_then(|()| std::fs::write(root.join("lone/passed.txt"), floor(&[A])))
        .and_then(|()| std::fs::write(root.join(&copy), A_TEXT));
    assert!(made.is_ok(), "{made:?}");
    let lone = "tool `replay` failed: the kit's folder `lone/vectors`, beside `lone/passed.txt`, is no folder. — fix: Give the file of the vectors that pass that sits beside the kit's folder `vectors/`, as `spec/passed.txt` sits beside `spec/vectors/`.".to_owned();
    let outside = |flag: &str| {
        format!(
            "tool `replay` failed: `{flag}` takes only vectors of the kit, the files of `spec/vectors`, and was given `{copy}`. — fix: Give `spec/vectors`, or files of it."
        )
    };
    let a = path_of_a();
    let cases: [(&[&str], String); 4] = [
        (&["--passed", "lone/passed.txt", &a], lone.clone()),
        (&["--write", "lone/passed.txt", &a], lone),
        (&["--passed", "spec/passed.txt", &copy], outside("--passed")),
        (&["--write", "spec/passed.txt", &copy], outside("--write")),
    ];

    for (args, said) in cases {
        let ran = replay(&root, args);

        assert_eq!(ran.status.code(), Some(2), "{args:?}");
        assert!(
            text(&ran.stderr).lines().any(|line| line == said),
            "{args:?}: {}",
            text(&ran.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}
