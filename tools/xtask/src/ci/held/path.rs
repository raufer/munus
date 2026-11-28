// SPDX-License-Identifier: Apache-2.0
//! One path of the tree against the held paths, and the owners that the
//! code-owners file names: what `cargo xtask land` asks of a change.
//!
//! The held paths are judged elsewhere pattern against pattern, each of
//! [`HELD`] against a line of the file. Here a pattern is read against one
//! path, as the file reads it: a folder holds every path under it and never
//! a file of its own name, a file holds itself, and a name under `**` holds
//! that name at any depth. Names are compared as they are written, since
//! GitHub reads the file with regard to case.

use std::collections::BTreeSet;

use super::{HELD, Part, Reading, could_be, parts, read};

/// Returns every owner that the code-owners file, whose text is `text`,
/// names on a line, each as the file writes it, such as `@name`.
#[must_use]
pub fn owners(text: &str) -> BTreeSet<&str> {
    read(text)
        .into_iter()
        .flat_map(|line| line.owners)
        .collect()
}

/// Returns the held path that holds `path`, a path of the tree from its
/// root, or none.
#[must_use]
pub fn holds(path: &str) -> Option<&'static str> {
    let names: Vec<&str> = path.split('/').filter(|name| !name.is_empty()).collect();
    HELD.iter().copied().find(|held| {
        let itself = fits(&parts(held, Reading::AsWritten), &names);
        if held.ends_with('/') {
            !itself && fits(&parts(held, Reading::Below), &names)
        } else {
            itself
        }
    })
}

/// Whether a pattern, by its parts, matches one path, by its names. A name
/// of the pattern is compared as it is written, and as a glob where it
/// holds one.
fn fits(pattern: &[Part<'_>], names: &[&str]) -> bool {
    match (pattern.split_first(), names.split_first()) {
        (None, None) => true,
        (Some((Part::Any, rest)), _) => {
            fits(rest, names)
                || names
                    .split_first()
                    .is_some_and(|(_, tail)| fits(pattern, tail))
        }
        (Some((Part::Name(wanted), rest)), Some((name, tail))) => {
            let glob = wanted.contains(['*', '?', '[']);
            (wanted == name || (glob && could_be(wanted, name))) && fits(rest, tail)
        }
        (None, Some(_)) | (Some((Part::Name(_), _)), None) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{HELD, holds, owners};

    /// A path of the tree is held by the pattern that holds it, and a path that only looks like one is not.
    ///
    /// Scenario: paths of the tree, each beside the held paths as the tool
    /// lists them: a file under a held folder, three held files, a name held
    /// at any depth, at the root's side and deep; then near misses: a
    /// manifest that is not the root's, a folder whose name only begins as a
    /// held one does, a file whose name only begins as a held file's does, a
    /// held folder's own name as a file, a held file's name in another
    /// folder, and a held name in another case. Then each pattern of `HELD`
    /// beside a path of its own shape.
    ///
    /// Expected behavior:
    /// - `tools/xtask/src/lib.rs` is held by `/tools/xtask/`, `Cargo.toml` by
    ///   `/Cargo.toml`, `.github/allowed_signers` by `/.github/`, and
    ///   `clippy.toml` by `/clippy.toml`;
    /// - `crates/cli/clippy.toml` is held by `**/clippy.toml`,
    ///   `models/reference/tests/conftest.py` by `/models/`, and
    ///   `site/conftest.py` by `**/conftest.py`;
    /// - `crates/cli/cli/Cargo.toml`, `LICENSES-old/a.txt`, `known.toml.bak`,
    ///   `models`, `docs/CONTRIBUTING.md` and `license` are held by nothing;
    /// - every pattern of `HELD` holds a path of its own shape.
    #[test]
    fn a_path_is_held_by_the_pattern_that_holds_it_and_a_near_miss_is_not() {
        assert_eq!(holds("tools/xtask/src/lib.rs"), Some("/tools/xtask/"));
        assert_eq!(holds("Cargo.toml"), Some("/Cargo.toml"));
        assert_eq!(holds(".github/allowed_signers"), Some("/.github/"));
        assert_eq!(holds("clippy.toml"), Some("/clippy.toml"));

        assert_eq!(holds("crates/cli/clippy.toml"), Some("**/clippy.toml"));
        assert_eq!(
            holds("models/reference/tests/conftest.py"),
            Some("/models/")
        );
        assert_eq!(holds("site/conftest.py"), Some("**/conftest.py"));

        for free in [
            "crates/cli/cli/Cargo.toml",
            "LICENSES-old/a.txt",
            "known.toml.bak",
            "models",
            "docs/CONTRIBUTING.md",
            "license",
        ] {
            assert_eq!(holds(free), None, "{free}");
        }

        for held in HELD {
            let inside = held.trim_start_matches("**").trim_start_matches('/');
            let path = if held.ends_with('/') {
                format!("{inside}a")
            } else {
                inside.to_owned()
            };
            assert!(holds(&path).is_some(), "{held}");
        }
    }

    /// The owners of the code-owners file are every name its lines give, each once.
    ///
    /// Scenario: a code-owners file of a comment that names `@nobody`, two
    /// lines that name `@owner`, one that names `@owner` and `@second`, and a
    /// line with a pattern and no owner.
    ///
    /// Expected behavior:
    /// - the owners are `@owner` and `@second`, and no other.
    #[test]
    fn the_owners_are_every_name_the_lines_give_each_once() {
        let text =
            "# @nobody holds nothing\n/a/ @owner\n/b @owner # as above\n/c/ @owner @second\n/d/\n";

        let found: Vec<&str> = owners(text).into_iter().collect();

        assert_eq!(found, ["@owner", "@second"]);
    }
}
