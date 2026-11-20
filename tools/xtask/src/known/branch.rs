// SPDX-License-Identifier: Apache-2.0
//! What `KNOWN-001` and `TEST-016` read of the branch, from git: the trailers
//! of its commits, read by git's own parser, and a file's text at the base.
//!
//! The branch is the commits from the commit that the changed set is measured
//! from to `HEAD`: the base that `verify` already uses.

use std::path::Path;

use crate::finding::ToolFailure;
use crate::system::{Invocation, Output, System};

/// The trailer that admits an entry of the list.
pub const KNOWN_FINDING: &str = "Known-Finding";

/// The trailer that answers for a test that is removed, skipped or loosened.
pub const TEST_CHANGE: &str = "Test-Change";

/// Holds one trailer of a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trailer {
    /// Its key, as the commit spells it.
    pub key: String,
    /// Its value, its folded lines joined.
    pub value: String,
}

impl Trailer {
    /// Returns whether this trailer is a `key` trailer; git's own matching of
    /// keys ignores case.
    #[must_use]
    pub fn is(&self, key: &str) -> bool {
        self.key.eq_ignore_ascii_case(key)
    }
}

/// Returns the `Known-Finding` and `Test-Change` trailers of the commits in
/// `from..HEAD`, newest commit first.
///
/// # Errors
///
/// Returns a failure of `git` when `git log` cannot run or fails.
pub fn trailers(system: &dyn System, root: &Path, from: &str) -> Result<Vec<Trailer>, ToolFailure> {
    let format = format!("--format=%(trailers:key={KNOWN_FINDING},key={TEST_CHANGE},unfold)");
    let range = format!("{from}..HEAD");
    let output = git(system, root, &["log", &format, &range])?;
    Ok(read_trailers(&output.stdout))
}

/// Reads what `git log --format=%(trailers:…)` printed: one `Key: value`
/// line for each trailer.
#[must_use]
pub fn read_trailers(text: &str) -> Vec<Trailer> {
    text.lines()
        .filter_map(|line| line.split_once(':'))
        .map(|(key, value)| Trailer {
            key: key.trim().to_owned(),
            value: value.trim().to_owned(),
        })
        .filter(|trailer| !trailer.key.is_empty())
        .collect()
}

/// Returns the text at `from` of each of `paths` that the commit holds, as
/// `(path, text)`; a path the commit does not hold is left out.
///
/// # Errors
///
/// Returns a failure of `git` when it cannot read the commit, as in a
/// shallow history that does not reach it.
pub fn at_base(
    system: &dyn System,
    root: &Path,
    from: &str,
    paths: &[&str],
) -> Result<Vec<(String, String)>, ToolFailure> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let mut args = vec!["ls-tree", "-z", "--name-only", from, "--"];
    args.extend_from_slice(paths);
    let held = git(system, root, &args)?;
    let mut texts = Vec::new();
    for path in held.stdout.split('\0').filter(|path| !path.is_empty()) {
        let shown = git(system, root, &["show", &format!("{from}:./{path}")])?;
        texts.push((path.to_owned(), shown.stdout));
    }
    Ok(texts)
}

/// Runs git at `root` and returns what it printed when it succeeded.
fn git(system: &dyn System, root: &Path, args: &[&str]) -> Result<Output, ToolFailure> {
    let invocation = Invocation::new("git", args, root);
    let failed = |said: String| {
        let command = args.first().copied().unwrap_or_default();
        ToolFailure::new(
            "git",
            &format!("`git {command}` failed while the branch was read.{said}"),
            &format!(
                "Run `{}` in the repository to read its error, and correct what stops it; a shallow history needs `git fetch --deepen`.",
                invocation.short()
            ),
        )
    };
    let output = system.run(&invocation).map_err(|_| failed(String::new()))?;
    if output.succeeded() {
        return Ok(output);
    }
    // git ends a failure with a hint on its usage; its reason is the line
    // that opens with `fatal:`.
    let said = output
        .stderr
        .lines()
        .find(|line| line.starts_with("fatal:"))
        .map_or_else(|| output.last_words(), str::to_owned);
    Err(failed(format!(" It printed: {said}")))
}

#[cfg(test)]
mod tests {
    use super::{Trailer, read_trailers};

    /// What git 2.50.1 printed for four commits, newest first: two trailers,
    /// the first folded over two lines; none; a `Test-Change:` line in the
    /// body and not in the last paragraph, which git does not read as a
    /// trailer; and a key in lower case.
    const LOG: &str = "Known-Finding: TEST-017 \"a.rs: fn f() {\" kept until the parser has a reader\nTest-Change: a.rs::tests::old folded into the family\n\n\n\ntest-change: b.py::test_x the oracle moved\n\n";

    /// Each trailer line that git prints is a key and a value, and a key is
    /// matched in either case.
    ///
    /// Scenario: what git printed of the trailers of four commits, newest
    /// first: a `Known-Finding` and a `Test-Change`, the first folded over two
    /// lines in its commit; none; a `Test-Change` line in a commit's body,
    /// which git does not read as a trailer; and a `test-change` in lower case.
    ///
    /// Expected behavior:
    /// - the trailers read are, in order, the `Known-Finding` with its whole
    ///   value, the `Test-Change`, and the `test-change` with its value, and no
    ///   other;
    /// - the second and the third are each a `Test-Change`, whatever their
    ///   case.
    #[test]
    fn each_trailer_line_is_a_key_and_a_value_and_keys_ignore_case() {
        let found = read_trailers(LOG);

        assert_eq!(
            found,
            [
                Trailer {
                    key: "Known-Finding".to_owned(),
                    value: "TEST-017 \"a.rs: fn f() {\" kept until the parser has a reader"
                        .to_owned()
                },
                Trailer {
                    key: "Test-Change".to_owned(),
                    value: "a.rs::tests::old folded into the family".to_owned()
                },
                Trailer {
                    key: "test-change".to_owned(),
                    value: "b.py::test_x the oracle moved".to_owned()
                },
            ]
        );
        assert!(
            found
                .iter()
                .skip(1)
                .all(|trailer| trailer.is("Test-Change"))
        );
    }
}
