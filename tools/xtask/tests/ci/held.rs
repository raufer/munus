// SPDX-License-Identifier: Apache-2.0
//! The held paths, stated once in the tool, and `.github/CODEOWNERS` held to
//! them: the repository's file passes, and a line taken out, a line narrowed
//! and a line that names no owner are each a finding that names the path, as
//! is a file that cannot be read when `ci shape` runs.

use std::path::PathBuf;

use xtask::ci::held::{HELD, findings};
use xtask::finding::Exit;

use crate::{Files, fixed_instant};

/// The repository's code-owners file, workflow and action, as committed.
const OWNERS: &str = include_str!("../../../../.github/CODEOWNERS");
const CI: &str = include_str!("../../../../.github/workflows/ci.yml");
const RELEASE_TOOL: &str = include_str!("../../../../.github/actions/release-tool/action.yml");

/// The findings of the file with `old` replaced by `new`, once, as the head
/// of each, `path:line`, and its message.
fn planted(old: &str, new: &str) -> Vec<(String, String)> {
    assert_eq!(OWNERS.matches(old).count(), 1, "{old}");
    findings(&OWNERS.replacen(old, new, 1))
        .into_iter()
        .map(|finding| {
            (
                format!("{}:{}", finding.path, finding.line),
                finding.message,
            )
        })
        .collect()
}

/// The line, from 1, of the first line of the file that is `line`.
fn line_of(text: &str, line: &str) -> usize {
    text.lines()
        .position(|each| each == line)
        .map_or(0, |at| at + 1)
}

/// A line that holds a held path for other owners is found.
///
/// Scenario: the line of the code-owners file that holds `/deny.toml` is
/// given another owner in place of the file's owners, and in another copy
/// one more owner beside them.
///
/// Expected behavior:
/// - the other owner is one finding at that line, naming it and the owners
///   that the other held lines name;
/// - the added owner is one finding at that line, naming both owners.
#[test]
fn a_line_that_holds_a_held_path_for_other_owners_is_found() {
    let line = OWNERS
        .lines()
        .find(|line| line.starts_with("/deny.toml "))
        .unwrap_or_default();
    let owners = line
        .split_whitespace()
        .skip(1)
        .collect::<Vec<_>>()
        .join(" ");
    let other = planted(&format!("{line}\n"), "/deny.toml @someone-else\n");
    let added = planted(
        &format!("{line}\n"),
        &format!("/deny.toml {owners} @someone-else\n"),
    );
    let at = format!(".github/CODEOWNERS:{}", line_of(OWNERS, line));
    let said = |named: &str| {
        format!(
            "The line `/deny.toml` names the owners `{named}`, and the other lines that hold a held path name `{owners}`, so its paths wait for others than every held path does."
        )
    };

    assert_eq!(other, [(at.clone(), said("@someone-else"))]);
    let mut both: Vec<&str> = vec![owners.as_str(), "@someone-else"];
    both.sort_unstable();
    assert_eq!(added, [(at, said(&both.join(" ")))]);
}

#[test]
fn the_repository_s_code_owners_file_holds_every_held_path() {
    assert_eq!(findings(OWNERS), Vec::new());
    for held in HELD {
        assert!(
            OWNERS
                .lines()
                .any(|line| line.split_whitespace().next() == Some(held)),
            "{held}"
        );
    }
}

#[test]
fn a_line_taken_out_is_a_finding_that_names_its_path() {
    let found = planted("/known.toml @raufer\n", "");

    assert_eq!(
        found,
        [(
            ".github/CODEOWNERS:1".to_owned(),
            "No line of `.github/CODEOWNERS` covers the held path `/known.toml`, so a change to it merges without its owner's review.".to_owned()
        )]
    );
}

#[test]
fn a_line_narrowed_to_a_part_is_a_finding_that_names_its_path_at_that_line() {
    let found = planted("/tools/xtask/ @raufer\n", "/tools/xtask/src/ @raufer\n");
    let at = line_of(OWNERS, "/tools/xtask/ @raufer");

    assert_eq!(
        found,
        [(
            format!(".github/CODEOWNERS:{at}"),
            "No line of `.github/CODEOWNERS` covers the held path `/tools/xtask/`, and the line `/tools/xtask/src/` holds only a part of it, so a change to it merges without its owner's review.".to_owned()
        )]
    );
}

#[test]
fn a_later_line_that_names_no_owner_takes_the_path_from_its_owner() {
    let found = planted(
        "/deny.toml @raufer\n",
        "/deny.toml @raufer\n/deny.toml # no owner\n",
    );
    let at = line_of(OWNERS, "/deny.toml @raufer") + 1;

    assert_eq!(
        found,
        [(
            format!(".github/CODEOWNERS:{at}"),
            "The held path `/deny.toml` is covered last by the line `/deny.toml`, which names no owner, so a change to it merges without its owner's review.".to_owned()
        )]
    );
}

#[test]
fn a_folder_that_holds_a_held_path_covers_it_and_a_line_of_every_path_too() {
    let without = planted("/.github/CODEOWNERS @raufer\n", "");
    let everything: Vec<String> = findings("* @raufer\n")
        .into_iter()
        .map(|finding| finding.message)
        .collect();

    assert_eq!(without, Vec::new());
    assert_eq!(
        everything,
        [
            "The line `*` holds a path that `HELD` of `tools/xtask/src/ci/held.rs` does not, so the held paths are stated in two places that can drift."
        ]
    );
}

/// The findings of the file with `line` appended, as in `planted`.
fn appended(line: &str) -> Vec<(String, String)> {
    planted(
        "**/conftest.py @raufer\n",
        &format!("**/conftest.py @raufer\n{line}\n"),
    )
}

/// The line, from 1, that a line appended to the file takes.
fn last() -> usize {
    OWNERS.lines().count() + 1
}

/// What a later line that reaches into `/tools/xtask/` with fewer owners
/// says, at the appended line.
fn reaching(pattern: &str) -> (String, String) {
    (
        format!(".github/CODEOWNERS:{}", last()),
        format!(
            "The line `{pattern}` comes after the line `/tools/xtask/` that holds `/tools/xtask/`, can match a path inside it, and names fewer of its owners, so a change there merges without their review."
        ),
    )
}

#[test]
fn a_later_line_under_a_held_folder_with_no_owner_or_another_owner_is_found() {
    let ownerless = appended("/tools/xtask/src/ci/held.rs");
    let another = appended("/tools/xtask/src/ci/held.rs @someone-else");

    assert_eq!(ownerless, [reaching("/tools/xtask/src/ci/held.rs")]);
    assert_eq!(another, [reaching("/tools/xtask/src/ci/held.rs")]);
}

#[test]
fn a_later_glob_that_reaches_into_a_held_folder_is_found() {
    for glob in ["*.rs", "**/held.rs"] {
        let found = appended(glob);

        assert!(found.contains(&reaching(glob)), "{found:?}");
        assert!(
            found
                .iter()
                .all(|(at, _)| *at == format!(".github/CODEOWNERS:{}", last())),
            "{found:?}"
        );
    }
}

#[test]
fn a_later_line_under_a_held_folder_that_keeps_its_owners_is_no_finding() {
    assert_eq!(appended("/tools/xtask/src/ @raufer"), Vec::new());
}

#[test]
fn a_held_line_that_held_does_not_list_is_found() {
    assert_eq!(
        appended("/site/ @raufer"),
        [(
            format!(".github/CODEOWNERS:{}", last()),
            "The line `/site/` holds a path that `HELD` of `tools/xtask/src/ci/held.rs` does not, so the held paths are stated in two places that can drift.".to_owned()
        )]
    );
}

/// Runs `cargo xtask ci shape` on a machine that holds the workflow, the
/// action and, when given, the code-owners file.
fn shaped(owners: Option<&str>) -> (Exit, Vec<String>) {
    let mut files = vec![
        (PathBuf::from(".github/workflows/ci.yml"), CI.to_owned()),
        (
            PathBuf::from(".github/actions/release-tool/action.yml"),
            RELEASE_TOOL.to_owned(),
        ),
    ];
    if let Some(owners) = owners {
        files.push((PathBuf::from(".github/CODEOWNERS"), owners.to_owned()));
    }
    let machine = Files {
        files,
        clock: fixed_instant(),
    };
    let args = ["ci", "shape"].map(str::to_owned);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let exit = xtask::run(&args, &machine, &mut out, &mut err);
    let printed = String::from_utf8_lossy(&out)
        .lines()
        .map(str::to_owned)
        .collect();
    (exit, printed)
}

#[test]
fn ci_shape_holds_the_code_owners_file_and_one_it_cannot_read_is_a_finding() {
    let (held, printed) = shaped(Some(OWNERS));
    let (missing, said) = shaped(None);
    let (lacking, told) = shaped(Some(&OWNERS.replacen("/known.toml @raufer\n", "", 1)));

    assert_eq!((held, printed), (Exit::Clean, Vec::<String>::new()));
    assert_eq!(
        (lacking, told),
        (
            Exit::Findings,
            vec!["[ci] .github/CODEOWNERS:1: No line of `.github/CODEOWNERS` covers the held path `/known.toml`, so a change to it merges without its owner's review. — fix: Add the line `/known.toml` with its owners, as the other held paths have theirs; the held paths are `HELD` of `tools/xtask/src/ci/held.rs`.".to_owned()]
        )
    );
    assert_eq!(missing, Exit::Findings);
    assert_eq!(
        said,
        [
            "[ci] .github/CODEOWNERS:1: The file `.github/CODEOWNERS` cannot be read (No such file or directory), so no held path waits for its owner's review. — fix: Write `.github/CODEOWNERS` with a line, and its owners, for each held path of `HELD` in `tools/xtask/src/ci/held.rs`."
        ]
    );
}
