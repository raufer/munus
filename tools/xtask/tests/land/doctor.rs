// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask doctor --land`: the programs that `land` runs and no pin
//! fixes start, and say a version.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, run};

/// The first line that `gh --version` printed, of the two it prints.
const VERSION: &str = "gh version 2.92.0 (2026-04-28)\n";

/// The fix of every failure of `gh`.
const FIX: &str = " — fix: Install `gh`, put it on `PATH`, and sign in with `gh auth login`; `cargo xtask doctor --land` checks that it starts.";

/// `doctor --land` passes where `gh` starts and says a version, and asks no pinned tool.
///
/// Scenario: a clean machine on which `gh --version` prints its version.
///
/// Expected behavior:
/// - `doctor --land` exits 0 and prints nothing;
/// - the one program it starts beside `cargo metadata` is `gh --version`:
///   it asks no pinned tool for its version.
#[test]
fn doctor_land_passes_where_gh_starts_and_says_a_version_and_asks_no_pinned_tool() {
    let fake = Fake::clean().answering("gh --version", exits(0, VERSION));

    let run = run("doctor --land", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(run.err, Vec::<String>::new());
    assert_eq!(fake.lines("--version"), ["gh --version"]);
}

/// `doctor --land` fails as a tool where `gh` is missing, or says no version.
///
/// Scenario: a clean machine. What varies is `gh`: it is not on `PATH`; and
/// it starts, prints a line that holds no version, and exits 1.
///
/// Expected behavior:
/// - each exits 2 with no finding and one line of a failed tool, `gh`, with
///   how to install it;
/// - the first says that the program was not found on `PATH`, and the
///   second that `gh --version` reported no version.
#[test]
fn doctor_land_fails_as_a_tool_where_gh_is_missing_or_says_no_version() {
    let cases = [
        (
            Answer::Missing,
            "tool `gh` failed: The program `gh` was not found on `PATH`.",
        ),
        (
            Answer::Exits(1, String::new(), "cannot execute binary file\n".to_owned()),
            "tool `gh` failed: `gh --version` reported no version. It printed: cannot execute binary file.",
        ),
    ];
    for (answer, said) in cases {
        let fake = Fake::clean().answering("gh --version", answer);

        let run = run("doctor --land", &fake);

        assert_eq!(run.exit, Exit::ToolFailed, "{said}");
        assert_eq!(run.out, Vec::<String>::new(), "{said}");
        assert_eq!(run.err, [format!("{said}{FIX}")]);
    }
}

/// `doctor` alone never asks for `gh`, and `--release` with `--land` is refused.
///
/// Scenario: a clean machine on which no program `gh` exists; `doctor` is
/// run alone, then with both `--release` and `--land`.
///
/// Expected behavior:
/// - `doctor` alone exits 0, and never starts `gh`;
/// - `doctor --release --land` exits 2, with a failure of `xtask` that says
///   the two options exclude each other and gives the usage.
#[test]
fn doctor_alone_never_asks_for_gh_and_release_with_land_is_refused() {
    let fake = Fake::clean().answering("gh ", Answer::Missing);

    let alone = run("doctor", &fake);

    assert_eq!(alone.exit, Exit::Clean);
    assert!(!fake.ran("gh "));

    let both = run("doctor --release --land", &fake);

    assert_eq!(both.exit, Exit::ToolFailed);
    assert_eq!(
        both.err,
        [
            "tool `xtask` failed: `--release` and `--land` exclude each other. — fix: Run `cargo xtask doctor [--release | --land] [--format text|json|github]`."
        ]
    );
}
