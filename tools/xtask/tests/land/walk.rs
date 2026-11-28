// SPDX-License-Identifier: Apache-2.0
//! The walk of the model and the kernel, which a merge starts where the
//! change touches what is walked.
//!
//! No walk was started to write these, and what `gh workflow run` prints is
//! made by hand: `land` reads of it only a word that opens with `https://`,
//! where there is one.

use xtask::finding::Exit;

use crate::fake::{Answer, exits, run};
use crate::{LAND, MERGE, key, landable};

/// The note that follows a walk's start.
const NOTE: &str = "note: The change touches what is walked, so the walk of the model and the kernel was started on `main` by hand, a run of `.github/workflows/ci.yml`; `land` does not wait for it. Whoever landed the change reads the run: `gh run list --workflow ci.yml --event workflow_dispatch --limit 1` names it.";

/// Returns the files of a change to a page and to `path`, which was
/// `earlier` before the change where that is given.
fn files(path: &str, earlier: Option<&str>) -> String {
    let earlier = earlier.map_or_else(|| "null".to_owned(), |earlier| format!("\"{earlier}\""));
    format!(
        "{{\"filename\":\"docs/kit.md\",\"previous_filename\":null}}\n{{\"filename\":\"{path}\",\"previous_filename\":{earlier}}}\n"
    )
}

/// A merged change to the kernel, the replayer, the kit, a file of the workspace's build or a model starts the walk on `main`.
///
/// Scenario: the machine on which the pull request merges, with the files
/// it changes replaced by a page and one more. What varies is that file: a
/// vector of the kit; the floor; a file of the replayer; a file of the
/// kernel; the lockfile; the root manifest; the toolchain's file; a file of
/// a model; and a file renamed out of the kernel's folder.
///
/// Expected behavior:
/// - each exits 0;
/// - each starts the walk once, as a run by hand of `ci.yml` on `main`,
///   after the merge;
/// - each prints the merge's commit, then that the walk started, and a note
///   that says who reads its run and how to find it.
#[test]
fn a_merged_change_to_the_kernel_the_replayer_the_kit_or_a_model_starts_the_walk_on_main() {
    for (path, earlier) in [
        ("spec/vectors/a.jsonl", None),
        ("spec/passed.txt", None),
        ("tools/replay/src/lib.rs", None),
        ("crates/contexts/plane/domain/kernel/src/lib.rs", None),
        ("Cargo.lock", None),
        ("Cargo.toml", None),
        ("rust-toolchain.toml", None),
        ("models/reference/kernel/door.py", None),
        (
            "docs/moved.md",
            Some("crates/contexts/plane/domain/kernel/moved.md"),
        ),
    ] {
        let fake = landable().answering(key::FILES, exits(0, &files(path, earlier)));

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Clean, "{path}");
        assert_eq!(
            fake.lines(key::WALK),
            ["gh workflow run ci.yml --ref main"],
            "{path}"
        );
        assert_eq!(
            run.out,
            [format!("merged={MERGE}"), "walk=started".to_owned()],
            "{path}"
        );
        assert_eq!(run.err, [NOTE], "{path}");
    }
}

/// A merged change to nothing that is walked starts no walk.
///
/// Scenario: the machine on which the pull request merges, with the files
/// it changes replaced by a page and one more. What varies is that file: a
/// file of the tool; a crate beside the kernel; a crate's manifest that is
/// not the root's; and the specification's text.
///
/// Expected behavior:
/// - each exits 0 and prints the merge's commit alone;
/// - none starts a walk.
#[test]
fn a_merged_change_to_nothing_that_is_walked_starts_no_walk() {
    for path in [
        "tools/xtask/src/stage.rs",
        "crates/contexts/plane/domain/kernel-old/src/lib.rs",
        "crates/cli/cli/Cargo.toml",
        "docs/spec/kernel.md",
    ] {
        let fake = landable().answering(key::FILES, exits(0, &files(path, None)));

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Clean, "{path}");
        assert_eq!(run.out, [format!("merged={MERGE}")], "{path}");
        assert!(!fake.ran(key::WALK), "{path}");
    }
}

/// The walk's run is printed where `gh` names it.
///
/// Scenario: the machine on which the pull request merges a change to a
/// model, and `gh`, starting the walk, prints a line that holds the
/// address of the run it made.
///
/// Expected behavior:
/// - `land` exits 0;
/// - its second line of standard output gives that address as the walk.
#[test]
fn the_walk_s_run_is_printed_where_gh_names_it() {
    let fake = landable()
        .answering(
            key::FILES,
            exits(0, &files("models/reference/kernel/door.py", None)),
        )
        .answering(
            key::WALK,
            exits(
                0,
                "Created a run of ci.yml at main: https://host.invalid/runs/7\n",
            ),
        );

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        run.out,
        [
            format!("merged={MERGE}"),
            "walk=https://host.invalid/runs/7".to_owned()
        ]
    );
}

/// A walk that does not start is a tool's failure, after the merge's commit is said.
///
/// Scenario: the machine on which the pull request merges a change to a
/// model, but `gh` exits 1 when asked to start the walk.
///
/// Expected behavior:
/// - `land` exits 2;
/// - it prints the merge's commit on standard output, and no line for the
///   walk;
/// - its one line on standard error is a failure of `gh` that says the walk
///   did not start, gives what `gh` printed, and names the command to run.
#[test]
fn a_walk_that_does_not_start_is_a_tool_s_failure_after_the_merge_s_commit_is_said() {
    let fake = landable()
        .answering(
            key::FILES,
            exits(0, &files("models/reference/kernel/door.py", None)),
        )
        .answering(
            key::WALK,
            Answer::Exits(
                1,
                String::new(),
                "could not create workflow dispatch event\n".to_owned(),
            ),
        );

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.out, [format!("merged={MERGE}")]);
    assert_eq!(
        run.err,
        [
            "tool `gh` failed: The walk of the model and the kernel did not start: `gh workflow run ci.yml --ref main` printed: could not create workflow dispatch event. — fix: Run `gh workflow run ci.yml --ref main` in the checkout, and read its run."
        ]
    );
}
