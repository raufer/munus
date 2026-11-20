// SPDX-License-Identifier: Apache-2.0
//! The held paths: what waits for its owner's review before it merges,
//! stated once, in [`HELD`], and the code-owners file that GitHub reads,
//! `.github/CODEOWNERS`, held to it by `ci shape`.
//!
//! A held path is held when the last line of the file that covers it names
//! an owner. A line covers a held path when its pattern is the same, when it
//! is a folder from the root (`/tools/`) that holds it, or when it matches
//! every path (`*`, `**`, `/**`). A held path that no line covers is a
//! finding at the line that holds only a part of it, where one does, and
//! else at the first line: so a line taken out, and a line narrowed to a
//! part of what it held, are each a finding that names the path.

use crate::finding::Finding;

use super::shape::LINT;

/// The code-owners file, from the root.
pub const OWNERS: &str = ".github/CODEOWNERS";

/// The held paths, written as the code-owners file writes them: the
/// specification and its models, the licence, the workflows and this file,
/// the policy files, `verify`'s own code and configuration, and what
/// configures the lints, the format and the tests' runs wherever it sits.
pub const HELD: [&str; 22] = [
    "/docs/spec/",
    "/models/",
    "/LICENSE",
    "/NOTICE",
    "/LICENSES/",
    "/.github/",
    "/.github/CODEOWNERS",
    "/deny.toml",
    "/clippy.toml",
    "/REUSE.toml",
    "/rust-toolchain.toml",
    "/Cargo.toml",
    "/.cargo/",
    "/tools/xtask/",
    "/crates/map.toml",
    "/known.toml",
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
/// how many owners it names.
struct Line<'t> {
    number: u32,
    pattern: &'t str,
    owners: usize,
}

/// Returns a finding for each held path that the code-owners file, whose
/// text is `text`, leaves without an owner.
#[must_use]
pub fn findings(text: &str) -> Vec<Finding> {
    let lines = read(text);
    HELD.iter()
        .filter_map(|held| {
            let governing = lines.iter().rev().find(|line| covers(line.pattern, held));
            match governing {
                Some(line) if line.owners > 0 => None,
                Some(line) => Some(Finding::new(
                    LINT,
                    OWNERS,
                    line.number,
                    &format!("The held path `{held}` is covered last by the line `{}`, which names no owner, so a change to it merges without its owner's review", line.pattern),
                    "Give that line its owners, as the other held paths have theirs; the held paths are `HELD` of `tools/xtask/src/ci/held.rs`.",
                )),
                None => {
                    let part = lines.iter().find(|line| within(line.pattern, held));
                    let said = part.map_or_else(String::new, |line| {
                        format!(", and the line `{}` holds only a part of it", line.pattern)
                    });
                    Some(Finding::new(
                        LINT,
                        OWNERS,
                        part.map_or(1, |line| line.number),
                        &format!("No line of `{OWNERS}` covers the held path `{held}`{said}, so a change to it merges without its owner's review"),
                        &format!("Add the line `{held}` with its owners, as the other held paths have theirs; the held paths are `HELD` of `tools/xtask/src/ci/held.rs`."),
                    ))
                }
            }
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
            "The file `{OWNERS}` cannot be read ({why}), so no held path waits for its owner's review"
        ),
        &format!(
            "Write `{OWNERS}` with a line, and its owners, for each held path of `HELD` in `tools/xtask/src/ci/held.rs`."
        ),
    )
}

/// The lines of the file that name a pattern, each with its owners counted;
/// a comment, from `#`, is no part of a line.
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
                owners: words.filter(|word| word.contains('@')).count(),
            })
        })
        .collect()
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
    use super::{covers, within};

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
