// SPDX-License-Identifier: Apache-2.0
//! What `KNOWN-001` and `TEST-016` read of the branch, from git: the trailers
//! of its commits, read by git's own parser, and a file's text at the base.
//!
//! The branch is the commits from the commit that the changed set is measured
//! from to `HEAD`: the base that `verify` already uses.
//!
//! A trailer names an entry or a test when its value opens with that name,
//! then white space, then a reason; a trailer whose value is the name alone,
//! or the name and the place that a fix leaves for the reason, `<reason>`,
//! gives none, and admits nothing ([`Named`]). An entry's name is compared
//! byte for byte ([`Spelling::Exact`]): it holds no run of white space, so a
//! finding prints it whole. A test's name is its path and its name in the
//! file, compared with each run of white space as one space
//! ([`Spelling::Flat`]), as a finding prints it.

use std::path::Path;

use crate::finding::ToolFailure;
use crate::system::{Invocation, Output, System};

/// The trailer that admits an entry of the list.
pub const KNOWN_FINDING: &str = "Known-Finding";

/// The trailer that answers for a test that is removed, skipped or loosened.
pub const TEST_CHANGE: &str = "Test-Change";

/// What a fix writes where the reason goes, which is no reason.
const PLACEHOLDER: &str = "<reason>";

/// How many bytes of paths one command line holds at most: far below what a
/// system admits in one, so that a change of any size is read, in batches.
pub const LINE: usize = 100_000;

/// Holds one trailer of a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trailer {
    /// Its key, as the commit spells it.
    pub key: String,
    /// Its value, its folded lines joined.
    pub value: String,
}

/// Names whether the trailers name something, and with a reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    /// No trailer's value opens with the name.
    No,
    /// A trailer names it, and gives no reason.
    WithoutReason,
    /// A trailer names it, and then gives a reason.
    WithReason,
}

/// Names how a name is compared with a trailer's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spelling {
    /// Byte for byte.
    Exact,
    /// With each run of white space as one space.
    Flat,
}

impl Trailer {
    /// Returns whether this trailer is a `key` trailer; git's own matching of
    /// keys ignores case.
    #[must_use]
    pub fn is(&self, key: &str) -> bool {
        self.key.eq_ignore_ascii_case(key)
    }

    /// Returns whether this trailer is a `key` trailer that names `name`,
    /// and whether it gives a reason after it.
    #[must_use]
    pub fn names(&self, key: &str, name: &str, spelling: Spelling) -> Named {
        if !self.is(key) {
            return Named::No;
        }
        let rest = match spelling {
            Spelling::Exact => self.value.strip_prefix(name).map(str::to_owned),
            Spelling::Flat => flat(&self.value)
                .strip_prefix(&flat(name))
                .map(str::to_owned),
        };
        match rest.as_deref().map(|rest| (rest, rest.trim())) {
            None => Named::No,
            Some((rest, _)) if !rest.is_empty() && !rest.starts_with(char::is_whitespace) => {
                Named::No
            }
            Some((_, "" | PLACEHOLDER)) => Named::WithoutReason,
            Some(_) => Named::WithReason,
        }
    }
}

/// Returns how `trailers` name `name` under `key`: with a reason when one
/// does, else without one when one does, else not at all.
#[must_use]
pub fn named(trailers: &[Trailer], key: &str, name: &str, spelling: Spelling) -> Named {
    let found: Vec<Named> = trailers
        .iter()
        .map(|trailer| trailer.names(key, name, spelling))
        .collect();
    [Named::WithReason, Named::WithoutReason]
        .into_iter()
        .find(|wanted| found.contains(wanted))
        .unwrap_or(Named::No)
}

/// Returns `text` with each run of white space as one space, and none at
/// its ends.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// Returns the words that end a finding whose trailer is missing, or gives
/// no reason; `None` when a trailer names it with a reason.
#[must_use]
pub fn unanswered(named: Named, key: &str) -> Option<String> {
    match named {
        Named::WithReason => None,
        Named::WithoutReason => Some(format!("the `{key}` trailer that names it gives no reason")),
        Named::No => Some(format!(
            "no commit of the branch carries a `{key}` trailer that names it"
        )),
    }
}

/// Returns `paths` in runs that each hold at most `allowance` bytes, a path
/// alone when it is longer, in their order.
#[must_use]
pub fn batches<'a>(paths: &'a [&'a str], allowance: usize) -> Vec<&'a [&'a str]> {
    let mut found = Vec::new();
    let (mut start, mut held) = (0, 0);
    for (at, path) in paths.iter().enumerate() {
        if at > start && held + path.len() + 1 > allowance {
            found.extend(paths.get(start..at));
            (start, held) = (at, 0);
        }
        held += path.len() + 1;
    }
    found.extend(paths.get(start..).filter(|rest| !rest.is_empty()));
    found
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
    let mut texts = Vec::new();
    for batch in batches(paths, LINE) {
        let mut args = vec!["ls-tree", "-z", "--name-only", from, "--"];
        args.extend_from_slice(batch);
        let held = git(system, root, &args)?;
        for path in held.stdout.split('\0').filter(|path| !path.is_empty()) {
            let shown = git(system, root, &["show", &format!("{from}:./{path}")])?;
            texts.push((path.to_owned(), shown.stdout));
        }
    }
    Ok(texts)
}

/// Returns the text at `from` of each of `wanted` that the commit holds, as `(path, text)`, as
/// [`at_base`] does, in two programs a batch where it runs one a path: `git ls-tree -l` gives
/// each file's size, and one `git show` prints the files one after another, which the sizes
/// split. It stands beside [`at_base`] for a caller that reads hundreds of files at once, as
/// the stage `replay` reads the vectors a change records again: a program a path takes some
/// 50 ms each.
///
/// # Errors
///
/// Returns a failure of `git` when it cannot read the commit, or when what `git show` printed
/// is not as long as the sizes say.
pub fn at_base_together(
    system: &dyn System,
    root: &Path,
    from: &str,
    wanted: &[&str],
) -> Result<Vec<(String, String)>, ToolFailure> {
    let mut texts = Vec::new();
    for batch in batches(wanted, LINE / 2) {
        let mut args = vec!["ls-tree", "-l", "-z", from, "--"];
        args.extend_from_slice(batch);
        let held = git(system, root, &args)?;
        let sized: Vec<(&str, usize)> = held
            .stdout
            .split('\0')
            .filter_map(|entry| {
                let (meta, path) = entry.split_once('\t')?;
                let mut fields = meta.split_whitespace();
                let kind = fields.nth(1)?;
                let size = fields.nth(1)?.parse().ok()?;
                (kind == "blob").then_some((path, size))
            })
            .collect();
        if sized.is_empty() {
            continue;
        }
        let shown: Vec<String> = sized
            .iter()
            .map(|(path, _)| format!("{from}:./{path}"))
            .collect();
        let mut show = vec!["show"];
        show.extend(shown.iter().map(String::as_str));
        let printed = git(system, root, &show)?.stdout;
        let mut at = 0;
        for (path, size) in sized {
            let Some(text) = printed.get(at..at + size) else {
                return Err(ToolFailure::new(
                    "git",
                    &format!(
                        "`git show` printed {} bytes of the files at `{from}`, fewer than `git ls-tree -l` gives them, `{path}` among them",
                        printed.len()
                    ),
                    &format!(
                        "Run `git show {from}:./{path}` in the repository to read the file, and correct what stops it"
                    ),
                ));
            };
            texts.push((path.to_owned(), text.to_owned()));
            at += size;
        }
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
    use super::{
        KNOWN_FINDING, LINE, Named, Spelling, TEST_CHANGE, Trailer, batches, named, read_trailers,
    };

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

    fn test_change(value: &str) -> Trailer {
        Trailer {
            key: "Test-Change".to_owned(),
            value: value.to_owned(),
        }
    }

    /// A trailer names a test with a reason, without one, or not at all.
    ///
    /// Scenario: the test `a b.rs::tests::gone`, whose path holds a space, and
    /// a table of `Test-Change` values: the name and a reason; the name with
    /// its space doubled and a reason; the name alone; the name and white
    /// space; the name and the fix's own `<reason>`; a longer name that opens
    /// with it, and a reason; and the name under a `Known-Finding` key. What
    /// varies is the value.
    ///
    /// Expected behavior:
    /// - each value names the test as its row says: with a reason, without
    ///   one, or not at all.
    #[test]
    fn a_trailer_names_a_test_with_a_reason_without_one_or_not_at_all() {
        let name = "a b.rs::tests::gone";
        let cases = [
            ("a b.rs::tests::gone folded into kept", Named::WithReason),
            ("a  b.rs::tests::gone folded into kept", Named::WithReason),
            ("a b.rs::tests::gone", Named::WithoutReason),
            ("a b.rs::tests::gone   ", Named::WithoutReason),
            ("a b.rs::tests::gone <reason>", Named::WithoutReason),
            ("a b.rs::tests::gone_too a longer name", Named::No),
        ];
        for (value, expected) in cases {
            assert_eq!(
                test_change(value).names(TEST_CHANGE, name, Spelling::Flat),
                expected,
                "{value}"
            );
        }
        let other = Trailer {
            key: KNOWN_FINDING.to_owned(),
            value: format!("{name} a reason"),
        };
        assert_eq!(other.names(TEST_CHANGE, name, Spelling::Flat), Named::No);
    }

    /// An entry's name is matched byte for byte, and the trailers that name
    /// it with a reason outrank those without.
    ///
    /// Scenario: the entry `STRUCT-001 "a.rs"`, a trailer that names it with
    /// its space doubled and a reason, a trailer that names it alone, and the
    /// two trailers together.
    ///
    /// Expected behavior:
    /// - the doubled space names nothing;
    /// - the name alone names it without a reason;
    /// - with a trailer that gives a reason beside it, it is named with one.
    #[test]
    fn an_entry_is_matched_byte_for_byte_and_a_reason_outranks_none() {
        let name = "STRUCT-001 \"a.rs\"";
        let trailer = |value: &str| Trailer {
            key: KNOWN_FINDING.to_owned(),
            value: value.to_owned(),
        };
        let doubled = trailer("STRUCT-001  \"a.rs\" split in its own change");
        let alone = trailer(name);
        let reasoned = trailer("STRUCT-001 \"a.rs\" split in its own change");

        assert_eq!(
            named(&[doubled], KNOWN_FINDING, name, Spelling::Exact),
            Named::No
        );
        assert_eq!(
            named(
                std::slice::from_ref(&alone),
                KNOWN_FINDING,
                name,
                Spelling::Exact
            ),
            Named::WithoutReason
        );
        assert_eq!(
            named(&[alone, reasoned], KNOWN_FINDING, name, Spelling::Exact),
            Named::WithReason
        );
    }

    /// Paths go in batches of a bounded size, each path once and in order.
    ///
    /// Scenario: nine thousand paths of 60 bytes each, put in batches of at
    /// most 100,000 bytes; and a path longer than the allowance, between two
    /// short ones.
    ///
    /// Expected behavior:
    /// - the nine thousand paths come in six batches, each within the
    ///   allowance, and joined they are the paths in order;
    /// - the long path is a batch of its own, between the two short ones.
    #[test]
    fn paths_go_in_batches_of_a_bounded_size_each_once_and_in_order() {
        let paths: Vec<String> = (0..9000).map(|at| format!("{at:059}")).collect();
        let given: Vec<&str> = paths.iter().map(String::as_str).collect();
        let long = "x".repeat(120);

        let found = batches(&given, LINE);

        assert_eq!(found.len(), 6);
        assert!(
            found
                .iter()
                .all(|batch| batch.iter().map(|path| path.len() + 1).sum::<usize>() <= LINE)
        );
        assert_eq!(found.concat(), given);
        assert_eq!(
            batches(&["a", &long, "b"], 100),
            [vec!["a"], vec![long.as_str()], vec!["b"]]
        );
    }
}
