// SPDX-License-Identifier: Apache-2.0
//! The held paths: what needs its owner's approval when someone other than
//! that owner opens the change, as `GOVERNANCE.md` says, stated once, in
//! [`HELD`], and the code-owners file that GitHub reads,
//! `.github/CODEOWNERS`, held to it by `ci shape`.
//!
//! A held path is held when the last line of the file that covers it names
//! an owner. A line covers a held path when its pattern is the same, when it
//! is a folder from the root (`/tools/`) that holds it, or when it matches
//! every path (`*`, `**`, `/**`). A held path that no line covers is a
//! finding at the line that holds only a part of it, where one does, and
//! else at the first line: so a line taken out, and a line narrowed to a
//! part of what it held, are each a finding that names the path.
//!
//! The last line that matches a file wins, so a line after the one that
//! holds a path, that can match anything inside it and names fewer of its
//! owners, takes that part from them: it is a finding at its line. Whether
//! two patterns can match one path is read part by part, `**` as any parts
//! and two globs as meeting; a line's pattern is read as a folder too,
//! unless its last part has an extension.
//!
//! The two lists are one: a line that names an owner and holds a path that
//! `HELD` neither lists nor holds inside one of its paths is a finding too,
//! so a path enters `HELD` in the change that adds its line.
//!
//! Every line that holds a held path names one set of owners, the set that
//! most of them name: a line that names another is a finding, so one line
//! cannot hand a path to someone else. The owners are read from the file;
//! the tool names no one.
//!
//! What `cargo xtask land` asks of one change is in the module `path`:
//! whether a path of the tree is a held path ([`holds`]), and who the
//! file's owners are ([`owners`]).

mod path;

pub use path::{holds, owners};

use std::collections::BTreeSet;

use crate::finding::Finding;

use super::shape::{LINT, could_be};

/// The code-owners file, from the root.
pub const OWNERS: &str = ".github/CODEOWNERS";

/// The held paths, written as the code-owners file writes them: the
/// specification, its models and the vectors recorded from them, the
/// licence, the workflows and this file,
/// the policy files (the toolchain under both its names, and npm's
/// configuration of the root), `verify`'s own code and configuration, the
/// semantic tier's rules, cases and pin, the pages and guides that say how a
/// change is read and merged (how a change is made, who merges, the review
/// standard, the skills and what configures an agent's session), and what
/// configures the lints, the format and the tests' runs wherever it sits.
pub const HELD: [&str; 32] = [
    "/docs/spec/",
    "/models/",
    "/spec/",
    "/LICENSE",
    "/NOTICE",
    "/LICENSES/",
    "/.github/",
    "/.github/CODEOWNERS",
    "/packaging/",
    "/deny.toml",
    "/clippy.toml",
    "/REUSE.toml",
    "/rust-toolchain",
    "/rust-toolchain.toml",
    "/Cargo.toml",
    "/.cargo/",
    "/.npmrc",
    "/tools/xtask/",
    "/crates/map.toml",
    "/known.toml",
    "/.perch/",
    "/CONTRIBUTING.md",
    "/GOVERNANCE.md",
    "/docs/review.md",
    "/.agents/skills/",
    "/.claude/",
    "/.config/",
    "**/clippy.toml",
    "**/.clippy.toml",
    "**/rustfmt.toml",
    "**/.rustfmt.toml",
    "**/conftest.py",
];

/// The patterns that match every path.
const EVERYTHING: [&str; 3] = ["*", "**", "/**"];

/// One line of the file that names a pattern: its number, its pattern and
/// the owners it names.
struct Line<'t> {
    number: u32,
    pattern: &'t str,
    owners: Vec<&'t str>,
}

/// Names how a pattern is read: as written, or as a folder with every path
/// under it too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reading {
    /// The paths it names alone.
    AsWritten,
    /// The paths it names and every path under them.
    Below,
}

/// One part of a pattern, between two `/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part<'p> {
    /// `**`: any parts, none among them.
    Any,
    /// One name, which may hold a glob.
    Name(&'p str),
}

/// Returns a finding for each held path that the code-owners file, whose
/// text is `text`, leaves without an owner, and for each of its lines that
/// holds a path that `HELD` does not.
#[must_use]
pub fn findings(text: &str) -> Vec<Finding> {
    let lines = read(text);
    let mut found: Vec<Finding> = HELD.iter().flat_map(|held| owned(&lines, held)).collect();
    found.extend(unlisted(&lines));
    found.extend(one_set(&lines));
    found
}

/// The lines that hold a held path and name owners other than the set that
/// most of them name: every held path waits for one set of owners, read from
/// the file, so that one line cannot give a path to others.
fn one_set(lines: &[Line<'_>]) -> Vec<Finding> {
    let holding: Vec<&Line<'_>> = lines
        .iter()
        .filter(|line| !line.owners.is_empty())
        .filter(|line| HELD.iter().any(|held| covers(line.pattern, held)))
        .collect();
    let sets: Vec<BTreeSet<&str>> = holding
        .iter()
        .map(|line| line.owners.iter().copied().collect())
        .collect();
    let Some(common) = sets
        .iter()
        .max_by_key(|set| sets.iter().filter(|other| other == set).count())
    else {
        return Vec::new();
    };
    let named = common.iter().copied().collect::<Vec<_>>().join(" ");
    holding
        .iter()
        .zip(&sets)
        .filter(|(_, set)| *set != common)
        .map(|(line, set)| {
            Finding::new(
                LINT,
                OWNERS,
                line.number,
                &format!(
                    "The line `{}` names the owners `{}`, and the other lines that hold a held path name `{named}`, so its paths wait for others than every held path does",
                    line.pattern,
                    set.iter().copied().collect::<Vec<_>>().join(" ")
                ),
                &format!("Name `{named}` on the line, as every line that holds a held path does."),
            )
        })
        .collect()
}

/// The findings of one held path: no line covers it, the line that covers
/// it last names no owner, or a later line takes a part of it.
fn owned(lines: &[Line<'_>], held: &str) -> Vec<Finding> {
    let governing = lines.iter().rev().find(|line| covers(line.pattern, held));
    match governing {
        Some(line) if !line.owners.is_empty() => later(lines, held, line),
        Some(line) => vec![Finding::new(
            LINT,
            OWNERS,
            line.number,
            &format!(
                "The held path `{held}` is covered last by the line `{}`, which names no owner, so a change to it that someone else opens merges without its owner's approval",
                line.pattern
            ),
            "Give that line its owners, as the other held paths have theirs; the held paths are `HELD` of `tools/xtask/src/ci/held.rs`.",
        )],
        None => {
            let part = lines.iter().find(|line| within(line.pattern, held));
            let said = part.map_or_else(String::new, |line| {
                format!(", and the line `{}` holds only a part of it", line.pattern)
            });
            vec![Finding::new(
                LINT,
                OWNERS,
                part.map_or(1, |line| line.number),
                &format!(
                    "No line of `{OWNERS}` covers the held path `{held}`{said}, so a change to it that someone else opens merges without its owner's approval"
                ),
                &format!(
                    "Add the line `{held}` with its owners, as the other held paths have theirs; the held paths are `HELD` of `tools/xtask/src/ci/held.rs`."
                ),
            )]
        }
    }
}

/// The lines after the one that holds `held` that can match a path inside
/// it and name fewer of its owners.
fn later(lines: &[Line<'_>], held: &str, governing: &Line<'_>) -> Vec<Finding> {
    lines
        .iter()
        .filter(|line| line.number > governing.number && reaches(line.pattern, held))
        .filter(|line| !governing.owners.iter().all(|owner| line.owners.contains(owner)))
        .map(|line| {
            Finding::new(
                LINT,
                OWNERS,
                line.number,
                &format!("The line `{}` comes after the line `{}` that holds `{held}`, can match a path inside it, and names fewer of its owners, so a change there that someone else opens merges without their approval", line.pattern, governing.pattern),
                &format!("Give the line every owner of `{}` ({}), or take it out.", governing.pattern, governing.owners.join(" ")),
            )
        })
        .collect()
}

/// The lines that name an owner and hold a path that `HELD` does not.
fn unlisted(lines: &[Line<'_>]) -> Vec<Finding> {
    lines
        .iter()
        .filter(|line| !line.owners.is_empty())
        .filter(|line| !HELD.iter().any(|held| inside(line.pattern, held)))
        .map(|line| {
            Finding::new(
                LINT,
                OWNERS,
                line.number,
                &format!("The line `{}` holds a path that `HELD` of `tools/xtask/src/ci/held.rs` does not, so the held paths are stated in two places that can drift", line.pattern),
                &format!("Add `{}` to `HELD` in the change that adds its line, or take the line out.", line.pattern),
            )
        })
        .collect()
}

/// Returns the finding for a code-owners file that cannot be read.
#[must_use]
pub fn unread(why: &str) -> Finding {
    Finding::new(
        LINT,
        OWNERS,
        1,
        &format!(
            "The file `{OWNERS}` cannot be read ({why}), so no held path waits for its owner's approval"
        ),
        &format!(
            "Write `{OWNERS}` with a line, and its owners, for each held path of `HELD` in `tools/xtask/src/ci/held.rs`."
        ),
    )
}

/// The lines of the file that name a pattern, each with its owners; a
/// comment, from `#`, is no part of a line.
fn read(text: &str) -> Vec<Line<'_>> {
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let line = line.split_once('#').map_or(line, |(before, _)| before);
            let mut words = line.split_whitespace();
            let pattern = words.next()?;
            Some(Line {
                number: u32::try_from(index + 1).unwrap_or(u32::MAX),
                pattern,
                owners: words.filter(|word| word.contains('@')).collect(),
            })
        })
        .collect()
}

/// Whether a line's pattern can match a path inside a held path. A line's
/// pattern is read as a folder too, unless its last part has an extension.
fn reaches(pattern: &str, held: &str) -> bool {
    let line = if pattern.ends_with('/') || !has_extension(pattern) {
        Reading::Below
    } else {
        Reading::AsWritten
    };
    let held_as = if held.ends_with('/') {
        Reading::Below
    } else {
        Reading::AsWritten
    };
    EVERYTHING.contains(&pattern) || meets(&parts(pattern, line), &parts(held, held_as))
}

/// Whether a pattern's last part has an extension, a `.` after its first
/// character, and so names a file rather than a folder.
fn has_extension(pattern: &str) -> bool {
    pattern
        .rsplit('/')
        .next()
        .and_then(|last| last.get(1..))
        .is_some_and(|rest| rest.contains('.'))
}

/// Whether a line's pattern lies inside a held path: the same, in a folder
/// that `HELD` holds, or a file of a name that `HELD` holds everywhere.
fn inside(pattern: &str, held: &str) -> bool {
    covers(held, pattern)
        || held
            .strip_prefix("**/")
            .is_some_and(|name| pattern == name || pattern.ends_with(&format!("/{name}")))
}

/// The parts of a pattern. One with no `/` but at its end matches at any
/// depth; read as a folder, every path under it is added.
fn parts(pattern: &str, reading: Reading) -> Vec<Part<'_>> {
    let trimmed = pattern.trim_end_matches('/');
    let mut parts = Vec::new();
    if !trimmed.contains('/') {
        parts.push(Part::Any);
    }
    parts.extend(
        trimmed
            .trim_start_matches('/')
            .split('/')
            .filter(|part| !part.is_empty())
            .map(|part| {
                if part == "**" {
                    Part::Any
                } else {
                    Part::Name(part)
                }
            }),
    );
    match reading {
        Reading::Below => parts.push(Part::Any),
        Reading::AsWritten => {}
    }
    parts
}

/// Whether two patterns, by their parts, can match one path.
fn meets(one: &[Part<'_>], other: &[Part<'_>]) -> bool {
    match (one.split_first(), other.split_first()) {
        (None, None) => true,
        (Some((Part::Any, rest)), _) => {
            meets(rest, other)
                || other
                    .split_first()
                    .is_some_and(|(_, tail)| meets(one, tail))
        }
        (_, Some((Part::Any, rest))) => {
            meets(one, rest)
                || one
                    .split_first()
                    .is_some_and(|(_, tail)| meets(tail, other))
        }
        (Some((Part::Name(a), one_rest)), Some((Part::Name(b), other_rest))) => {
            names_meet(a, b) && meets(one_rest, other_rest)
        }
        (None, Some((Part::Name(_), _))) | (Some((Part::Name(_), _)), None) => false,
    }
}

/// Whether two names, either of which may hold a glob, can be one name; two
/// globs are taken to meet.
fn names_meet(one: &str, other: &str) -> bool {
    let glob = |name: &str| name.contains(['*', '?', '[']);
    match (glob(one), glob(other)) {
        (false, _) => could_be(other, one),
        (true, false) => could_be(one, other),
        (true, true) => true,
    }
}

/// Whether a line's pattern covers a held path: the same pattern, a folder
/// from the root that holds it, or one that matches every path.
fn covers(pattern: &str, held: &str) -> bool {
    pattern == held
        || EVERYTHING.contains(&pattern)
        || (pattern.starts_with('/') && pattern.ends_with('/') && held.starts_with(pattern))
}

/// Whether a line's pattern lies inside a held folder without covering it:
/// what is left of a line that was narrowed.
fn within(pattern: &str, held: &str) -> bool {
    held.ends_with('/') && pattern != held && pattern.starts_with(held)
}

#[cfg(test)]
mod tests {
    use super::{covers, inside, reaches, within};

    /// A line's pattern reaches a held path when some path matches both.
    ///
    /// Scenario: patterns of the code-owners file beside held paths: a file
    /// inside a held folder, `*.rs`, `**/held.rs` and a folder with a glob,
    /// each beside `/tools/xtask/`; a file beside the held pattern
    /// `**/clippy.toml`; and patterns that no path inside the held path
    /// matches: `*.rs` beside `/known.toml`, a sibling folder, and a file
    /// beside a folder of the same parent. Then patterns that lie inside a held
    /// path, and one that does not.
    ///
    /// Expected behavior:
    /// - `/tools/xtask/src/ci/held.rs`, `*.rs`, `**/held.rs` and
    ///   `/tools/*/src/` reach `/tools/xtask/`;
    /// - `/crates/cli/clippy.toml` reaches `**/clippy.toml`;
    /// - `*.rs` does not reach `/known.toml`, `/tools/replay/` does not reach
    ///   `/tools/xtask/`, and `/docs/guide.md` does not reach `/docs/spec/`;
    /// - `/tools/xtask/src/` lies inside `/tools/xtask/`, and
    ///   `/crates/cli/clippy.toml` inside `**/clippy.toml`;
    /// - `/packaging/` does not lie inside `/tools/xtask/`.
    #[test]
    fn a_pattern_reaches_a_held_path_when_some_path_matches_both() {
        assert!(reaches("/tools/xtask/src/ci/held.rs", "/tools/xtask/"));
        assert!(reaches("*.rs", "/tools/xtask/"));
        assert!(reaches("**/held.rs", "/tools/xtask/"));
        assert!(reaches("/tools/*/src/", "/tools/xtask/"));
        assert!(reaches("/crates/cli/clippy.toml", "**/clippy.toml"));
        assert!(!reaches("*.rs", "/known.toml"));
        assert!(!reaches("/tools/replay/", "/tools/xtask/"));
        assert!(!reaches("/docs/guide.md", "/docs/spec/"));
        assert!(inside("/tools/xtask/src/", "/tools/xtask/"));
        assert!(inside("/crates/cli/clippy.toml", "**/clippy.toml"));
        assert!(!inside("/packaging/", "/tools/xtask/"));
    }

    /// A line covers its own path, a path in its folder from the root, and
    /// every path when its pattern says so.
    ///
    /// Scenario: patterns of the code-owners file beside held paths: the same
    /// path, a folder from the root that holds the held path, `*` beside a path
    /// held everywhere, a folder inside the held one, a folder written without
    /// its closing slash, and a name written without its leading slash. Then
    /// three folders, each beside the held folder `/tools/xtask/`: one inside
    /// it, the same folder, and its parent.
    ///
    /// Expected behavior:
    /// - `/known.toml` covers `/known.toml`, `/.github/` covers
    ///   `/.github/CODEOWNERS`, and `*` covers `**/conftest.py`;
    /// - `/tools/xtask/src/` does not cover `/tools/xtask/`, `/.github` does
    ///   not cover `/.github/CODEOWNERS`, and `known.toml` does not cover
    ///   `/known.toml`;
    /// - `/tools/xtask/src/` lies within `/tools/xtask/` without covering it;
    /// - neither `/tools/xtask/` nor `/tools/` lies within `/tools/xtask/`.
    #[test]
    fn a_line_covers_its_own_path_a_path_in_its_folder_and_everything_when_it_says_so() {
        assert!(covers("/known.toml", "/known.toml"));
        assert!(covers("/.github/", "/.github/CODEOWNERS"));
        assert!(covers("*", "**/conftest.py"));
        assert!(!covers("/tools/xtask/src/", "/tools/xtask/"));
        assert!(!covers("/.github", "/.github/CODEOWNERS"));
        assert!(!covers("known.toml", "/known.toml"));
        assert!(within("/tools/xtask/src/", "/tools/xtask/"));
        assert!(!within("/tools/xtask/", "/tools/xtask/"));
        assert!(!within("/tools/", "/tools/xtask/"));
    }
}
