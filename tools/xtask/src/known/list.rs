// SPDX-License-Identifier: Apache-2.0
//! Reads `known.toml`: a table for each lint, a row for each key, and the
//! reason beside it; and says which lints the list may hold, and which stage
//! judges each.
//!
//! A key survives an edit elsewhere in its file, so it holds no line number.
//! For a lint of sizes (`STRUCT-001`, `STRUCT-006`) the key is the finding's
//! path, of which there is one finding at most, and the row also holds the
//! size that the list admits: the ledger of sizes. For any other lint the key
//! is the finding's path, `: `, and the text of the line it points at, trimmed.
//!
//! A lint may be listed only when a stage of `verify` produces it and can
//! find its entry stale ([`PRODUCERS`]): an entry that no run could judge
//! would never leave the list. A few may never be listed at all ([`NEVER`]).

use std::fmt::Write;
use std::path::Path;

use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::finding::Finding;
use crate::finding::lints::Staged;
use crate::map::LINTS as MAP_LINTS;
use crate::map::table::{line_of, quoted as listed};
use crate::rules::docstring::LINT as DOCSTRING_LINT;
use crate::rules::size::{FILE_LINT, FOLDER_LINT};
use crate::system::System;

/// The list's path, from the repository's root.
pub const PATH: &str = "known.toml";

/// The id of a fault of the list itself, as the map lint's own faults are
/// `map`: a file that cannot be read, a table it may not hold, an entry of
/// the wrong form, an entry whose finding is gone.
pub const LINT: Staged = Staged::Known;

/// Names what a stage covers when it runs, so that an entry outside it is not
/// judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Covers {
    /// The crates that the change affects.
    Crates,
    /// The whole workspace, whenever it runs.
    Workspace,
}

/// Holds a stage whose findings the list may hold, and the lints it produces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Producer {
    /// The stage's name, as its note shows it.
    pub stage: &'static str,
    /// The lints it produces that the list may hold.
    pub lints: &'static [&'static str],
    /// What it covers when it runs.
    pub covers: Covers,
}

/// The stages whose findings the list may hold.
pub const PRODUCERS: [Producer; 4] = [
    Producer {
        stage: "sizes",
        lints: &[FILE_LINT.id(), FOLDER_LINT.id()],
        covers: Covers::Crates,
    },
    Producer {
        stage: "ast-grep",
        lints: &["PORT-001", "TEST-002", "TEST-017"],
        covers: Covers::Crates,
    },
    Producer {
        stage: "map",
        lints: &MAP_LINTS,
        covers: Covers::Workspace,
    },
    Producer {
        stage: "features",
        lints: &["features"],
        covers: Covers::Crates,
    },
];

/// The lints whose rows hold a size, the ledger of sizes.
pub const SIZED: [&str; 2] = [FILE_LINT.id(), FOLDER_LINT.id()];

/// The lints the list may never hold, whatever stage produces them: what
/// happened, and what to do instead.
pub const NEVER: [(&str, &str, &str); 7] = [
    (
        "GUIDE-002",
        "`GUIDE-002` is a guide past its allowance, and an allowance is never a known finding.",
        "Remove the table, and bring the guide within its allowance.",
    ),
    (
        "LINTS-001",
        "`LINTS-001` is a crate that escapes the workspace's lints, a suppression, and a suppression names its lint and its reason in place.",
        "Remove the table, and give the crate `[lints]` with `workspace = true`.",
    ),
    (
        "LINTS-002",
        "`LINTS-002` is an inner `allow`, a suppression, and a suppression names its lint and its reason in place.",
        "Remove the table, and write `#[expect(<lint>, reason = \"…\")]` on the item where the lint fires.",
    ),
    (
        "KNOWN-001",
        "`KNOWN-001` guards this list, so an entry of it would admit the growth it refuses.",
        "Remove the table, and answer `KNOWN-001` with a `Known-Finding` trailer that names the entry.",
    ),
    (
        "TEST-016",
        "`TEST-016` guards the tests, and a commit answers it, never this list.",
        "Remove the table, and answer `TEST-016` with a `Test-Change` trailer that names the test.",
    ),
    (
        DOCSTRING_LINT.id(),
        "`TEST-005` is a test whose docstring is missing or not in the form, and a test's docstring is never a known finding.",
        "Remove the table, and write each test's docstring in the form that the finding's fix gives.",
    ),
    (
        LINT.id(),
        "`known` is a fault of this list itself.",
        "Remove the table, and correct the fault that `verify` reports.",
    ),
];

/// Returns the stage named `stage` when the list may hold its findings.
#[must_use]
pub fn producer(stage: &str) -> Option<&'static Producer> {
    PRODUCERS.iter().find(|producer| producer.stage == stage)
}

/// Returns the stage that produces `lint` when the list may hold it.
#[must_use]
pub fn producer_of(lint: &str) -> Option<&'static Producer> {
    let never = NEVER.iter().any(|(refused, _, _)| *refused == lint);
    PRODUCERS
        .iter()
        .find(|producer| !never && producer.lints.contains(&lint))
}

/// Holds one row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The lint, the row's table.
    pub lint: String,
    /// The key, as the row spells it.
    pub key: String,
    /// The size the row admits, for a lint of sizes.
    pub size: Option<u64>,
    /// Why the finding stays.
    pub reason: String,
    /// The row's line in the list.
    pub line: u32,
}

impl Entry {
    /// Returns the entry's name, as a `Known-Finding` trailer opens with it:
    /// the lint, a space, and the key in TOML's quotes, whose closing quote
    /// ends it, so that one name never names two entries.
    #[must_use]
    pub fn name(&self) -> String {
        format!("{} {}", self.lint, quoted(&self.key))
    }

    /// Returns the path that the key names.
    #[must_use]
    pub fn path(&self) -> &str {
        if self.size.is_some() {
            return &self.key;
        }
        self.key
            .split_once(": ")
            .map_or(self.key.as_str(), |(path, _)| path)
    }
}

/// Holds the list: its entries, and a finding for each fault.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct List {
    /// Every entry that reads, in the file's order.
    pub entries: Vec<Entry>,
    /// A `[known]` finding for each fault.
    pub faults: Vec<Finding>,
}

/// Reads the list of the repository at `root`. A repository without the file
/// lists nothing.
#[must_use]
pub fn load(system: &dyn System, root: &Path) -> List {
    let path = root.join(PATH);
    if !system.list(root).contains(&path) {
        return List::default();
    }
    match system.read(&path) {
        Ok(text) => read(&text),
        Err(why) => List {
            entries: Vec::new(),
            faults: vec![fault(
                1,
                &format!("The list cannot be read: {why}"),
                "Make `known.toml` readable, and run `cargo xtask verify` again.",
            )],
        },
    }
}

/// Reads the list from its text.
#[must_use]
pub fn read(text: &str) -> List {
    let mut found = List::default();
    let document = match DeTable::parse(text) {
        Ok(document) => document,
        Err(error) => {
            let at = error.span().map_or(0, |span| span.start);
            found.faults.push(fault(
                line_of(text, at),
                &format!(
                    "The file is not TOML that can be read: {}",
                    error.message().trim()
                ),
                "Correct the TOML at this line.",
            ));
            return found;
        }
    };
    for (lint, rows) in document.get_ref() {
        let header = line_of(text, lint.span().start);
        let lint = lint.get_ref().to_string();
        let DeValue::Table(rows) = rows.get_ref() else {
            found.faults.push(fault(
                header,
                &format!("`{lint}` is not a table of a lint's entries."),
                "Write it as `[<lint>]`, with one row for each key.",
            ));
            continue;
        };
        if let Some(refused) = refused(&lint, header) {
            found.faults.push(refused);
            continue;
        }
        for (key, value) in rows {
            match entry(&lint, key, value, text) {
                Ok(entry) => found.entries.push(entry),
                Err(refused) => found.faults.push(refused),
            }
        }
    }
    found.entries.sort_by_key(|entry| entry.line);
    found.faults.sort_by_key(|fault| fault.line);
    found
}

/// The finding for a table of a lint that the list may not hold.
fn refused(lint: &str, header: u32) -> Option<Finding> {
    if let Some((_, message, fix)) = NEVER.iter().find(|(never, _, _)| *never == lint) {
        return Some(fault(header, message, fix));
    }
    if producer_of(lint).is_some() {
        return None;
    }
    let lints: Vec<&str> = PRODUCERS
        .iter()
        .flat_map(|producer| producer.lints.iter().copied())
        .collect();
    Some(fault(
        header,
        &format!(
            "No stage that judges this list produces `{lint}`, so an entry of it could never be found stale, and the list would not shrink. The list holds {} alone.",
            listed(&lints)
        ),
        "Remove the table. Suppress a lint of the compiler, Clippy or rustdoc where it fires, with `#[expect(<lint>, reason = \"…\")]`, and fix any other finding.",
    ))
}

/// Reads one row of the table of `lint`.
fn entry(
    lint: &str,
    key: &Spanned<std::borrow::Cow<'_, str>>,
    value: &Spanned<DeValue<'_>>,
    text: &str,
) -> Result<Entry, Finding> {
    let row = line_of(text, key.span().start);
    let key = key.get_ref().to_string();
    let named = format!("{lint} {}", quoted(&key));
    let (size, reason) = if SIZED.contains(&lint) {
        sized(value.get_ref()).ok_or_else(|| {
            fault(
                row,
                &format!("The entry `{named}` is not `{{ size = <n>, reason = \"…\" }}`, the form of a lint of sizes."),
                "Write it as `\"<path>\" = { size = <n>, reason = \"…\" }`, with the size that the finding reports and why it stays.",
            )
        })?
    } else {
        let reason = value.get_ref().as_str().ok_or_else(|| {
            fault(
                row,
                &format!("The entry `{named}` is not a reason in quotes."),
                "Write it as `\"<path>: <the line>\" = \"…\"`, with why the finding stays.",
            )
        })?;
        if !key
            .split_once(": ")
            .is_some_and(|(path, text)| !path.is_empty() && !text.is_empty())
        {
            return Err(fault(
                row,
                &format!("The key `{named}` names no line of a file."),
                "Write the key as the finding's path, `: `, and the text of the line it points at, trimmed.",
            ));
        }
        (None, reason.to_owned())
    };
    if reason.trim().is_empty() {
        return Err(fault(
            row,
            &format!("The entry `{named}` gives no reason."),
            "Write why the finding stays, beside its key.",
        ));
    }
    Ok(Entry {
        lint: lint.to_owned(),
        key,
        size,
        reason,
        line: row,
    })
}

/// The size and the reason of a row of a lint of sizes, when it has both and
/// nothing else.
fn sized(value: &DeValue<'_>) -> Option<(Option<u64>, String)> {
    let DeValue::Table(row) = value else {
        return None;
    };
    let size = row.get("size")?.get_ref().as_integer()?;
    let size = u64::from_str_radix(size.as_str(), size.radix()).ok()?;
    let reason = row.get("reason")?.get_ref().as_str()?.to_owned();
    (row.len() == 2 && size > 0).then_some((Some(size), reason))
}

/// Returns `key` in TOML's basic quotes, as `known.toml` may spell it, each
/// white space escaped but a lone plain one, so a finding prints it whole.
#[must_use]
pub fn quoted(key: &str) -> String {
    let mut out = String::from("\"");
    for character in key.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            ' ' if !out.ends_with(' ') => out.push(' '),
            other if other.is_control() || other.is_whitespace() => {
                // Writing to a `String` cannot fail.
                write!(out, "\\u{:04X}", u32::from(other)).ok();
            }
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// Returns a `[known]` finding at `line` of the list.
#[must_use]
pub fn fault(line: u32, message: &str, fix: &str) -> Finding {
    Finding::new(LINT, PATH, line, message, fix)
}

#[cfg(test)]
mod tests {
    use super::{NEVER, PRODUCERS, SIZED, producer_of, quoted, read};

    /// A list with one row of each form, as the hub's example writes them.
    const LIST: &str = r#"# SPDX-License-Identifier: Apache-2.0
[STRUCT-001]
"crates/x/src/big.rs" = { size = 612, reason = "the parser's table, split in its own change" }

[TEST-017]
"crates/x/src/lib.rs: fn the_parser_runs() {" = "a smoke test of the parser, kept until it has a reader"
"#;

    /// A row of each form of `known.toml` reads with its line and its name.
    ///
    /// Scenario: a list, as the hub's example writes it, of one row under
    /// `STRUCT-001`, a file with its size of 612 and a reason, at line 3; and
    /// one row under `TEST-017`, a line of a file with a reason, at line 6.
    ///
    /// Expected behavior:
    /// - the list holds no fault;
    /// - its entries are, in order, `STRUCT-001 "crates/x/src/big.rs"` of size
    ///   612 at line 3, of the file `crates/x/src/big.rs`, and the entry of
    ///   `TEST-017` with no size at line 6, of the file `crates/x/src/lib.rs`.
    #[test]
    fn a_row_of_each_form_reads_with_its_line_and_its_name() {
        let list = read(LIST);

        assert_eq!(list.faults, []);
        let found: Vec<(String, Option<u64>, u32, &str)> = list
            .entries
            .iter()
            .map(|entry| (entry.name(), entry.size, entry.line, entry.path()))
            .collect();
        assert_eq!(
            found,
            [
                (
                    "STRUCT-001 \"crates/x/src/big.rs\"".to_owned(),
                    Some(612),
                    3,
                    "crates/x/src/big.rs"
                ),
                (
                    "TEST-017 \"crates/x/src/lib.rs: fn the_parser_runs() {\"".to_owned(),
                    None,
                    6,
                    "crates/x/src/lib.rs"
                ),
            ]
        );
    }

    /// A lint that may never be listed is refused at its table, whatever its
    /// rows.
    ///
    /// Scenario: a list with a table of `GUIDE-002`, at line 1, and a table of
    /// `LINTS-002`, at line 4, each with one row.
    ///
    /// Expected behavior:
    /// - the faults are the whole
    ///   ``[known] known.toml:1: `GUIDE-002` is a guide past its allowance, and an allowance is never a known finding. — fix: Remove the table, and bring the guide within its allowance.``
    ///   and the whole `[known]` fault at line 4 that says `LINTS-002` is an
    ///   inner `allow`, a suppression that names its lint and its reason in
    ///   place, with the fix to write `#[expect]` on the item, in that order;
    /// - the list admits no entry.
    #[test]
    fn a_lint_that_may_never_be_listed_is_refused_at_its_table_whatever_its_rows() {
        let list = read(
            "[GUIDE-002]\n\"AGENTS.md: x\" = \"long\"\n\n[LINTS-002]\n\"a.rs: #![allow(x)]\" = \"old\"\n",
        );

        let found: Vec<String> = list.faults.iter().map(ToString::to_string).collect();
        assert_eq!(
            found,
            [
                "[known] known.toml:1: `GUIDE-002` is a guide past its allowance, and an allowance is never a known finding. — fix: Remove the table, and bring the guide within its allowance.",
                "[known] known.toml:4: `LINTS-002` is an inner `allow`, a suppression, and a suppression names its lint and its reason in place. — fix: Remove the table, and write `#[expect(<lint>, reason = \"…\")]` on the item where the lint fires.",
            ]
        );
        assert_eq!(list.entries, []);
    }

    /// A lint that no stage judging the list produces is refused.
    ///
    /// Scenario: the list holds a table of `clippy::too_many_lines`, a lint
    /// of Clippy's that no stage judging the list produces.
    ///
    /// Expected behavior:
    /// - the table admits no entry;
    /// - the first fault is asserted whole, at the table's line 1: it names
    ///   the lint; it says that an entry of it could never be found stale, so
    ///   the list would not shrink; it names every lint the list may hold,
    ///   `MAP-011` and `features` among them; and its fix is to remove the
    ///   table and suppress a lint of the compiler, Clippy or rustdoc where it
    ///   fires.
    #[test]
    fn a_lint_that_no_stage_judging_the_list_produces_is_refused() {
        let list = read("[\"clippy::too_many_lines\"]\n\"a.rs: fn f() {\" = \"long\"\n");

        assert_eq!(list.entries, []);
        assert_eq!(
            list.faults.first().map(ToString::to_string),
            Some("[known] known.toml:1: No stage that judges this list produces `clippy::too_many_lines`, so an entry of it could never be found stale, and the list would not shrink. The list holds `STRUCT-001`, `STRUCT-006`, `PORT-001`, `TEST-002`, `TEST-017`, `MAP-001`, `MAP-002`, `MAP-003`, `MAP-004`, `MAP-005`, `MAP-007`, `MAP-012`, `MAP-011` and `features` alone. — fix: Remove the table. Suppress a lint of the compiler, Clippy or rustdoc where it fires, with `#[expect(<lint>, reason = \"…\")]`, and fix any other finding.".to_owned())
        );
    }

    /// No lint that may never be listed has a stage that judges the list, and
    /// every lint of sizes has one.
    ///
    /// Scenario: every lint of `NEVER`, beside the lints that each stage of
    /// `PRODUCERS` produces; and every lint of `SIZED`.
    ///
    /// Expected behavior:
    /// - no stage produces a lint of `NEVER`, and none is found as its
    ///   producer;
    /// - each lint of `SIZED` has a producer.
    #[test]
    fn no_lint_that_may_never_be_listed_has_a_stage_that_judges_it() {
        for (never, _, _) in NEVER {
            assert!(
                PRODUCERS
                    .iter()
                    .all(|producer| !producer.lints.contains(&never)),
                "{never}"
            );
            assert_eq!(producer_of(never), None);
        }
        assert!(SIZED.iter().all(|lint| producer_of(lint).is_some()));
    }

    /// A row of the wrong form is a fault at its line, and the other rows still
    /// read.
    ///
    /// Scenario: a list whose table of `STRUCT-001` holds a row with a reason
    /// and no size, at line 2, a row of the right form, and a row of size 0, at
    /// line 4; and whose table of `TEST-017` holds a key that names no line of
    /// a file, at line 7, a row whose reason is a number, at line 8, and a row
    /// whose reason is a space, at line 9.
    ///
    /// Expected behavior:
    /// - the faults are, in order, each message asserted whole and naming its
    ///   entry or key: at line 2 and at line 4, an entry of `STRUCT-001` that
    ///   is not `{ size = <n>, reason = "…" }`, the form of a lint of sizes; at
    ///   line 7, a key that names no line of a file; at line 8, an entry that
    ///   is not a reason in quotes; at line 9, an entry that gives no reason;
    /// - the one row of the right form is the list's one entry.
    #[test]
    fn a_row_of_the_wrong_form_is_a_fault_at_its_line_and_the_others_read() {
        let list = read(
            "[STRUCT-001]\n\"a.rs\" = \"no size\"\n\"b.rs\" = { size = 600, reason = \"kept\" }\n\"c.rs\" = { size = 0, reason = \"x\" }\n\n[TEST-017]\n\"a.rs\" = \"no line\"\n\"a.rs: fn f() {\" = 3\n\"a.rs: fn g() {\" = \" \"\n",
        );

        let lines: Vec<String> = list
            .faults
            .iter()
            .map(|fault| format!("{}: {}", fault.line, fault.message))
            .collect();
        assert_eq!(
            lines,
            [
                "2: The entry `STRUCT-001 \"a.rs\"` is not `{ size = <n>, reason = \"…\" }`, the form of a lint of sizes.",
                "4: The entry `STRUCT-001 \"c.rs\"` is not `{ size = <n>, reason = \"…\" }`, the form of a lint of sizes.",
                "7: The key `TEST-017 \"a.rs\"` names no line of a file.",
                "8: The entry `TEST-017 \"a.rs: fn f() {\"` is not a reason in quotes.",
                "9: The entry `TEST-017 \"a.rs: fn g() {\"` gives no reason.",
            ]
        );
        assert_eq!(list.entries.len(), 1);
    }

    /// Text that is not TOML is one fault, at its line.
    ///
    /// Scenario: a list whose second line opens a key and gives it no value.
    ///
    /// Expected behavior:
    /// - the list holds one fault;
    /// - it is at line 2.
    #[test]
    fn text_that_is_not_toml_is_one_fault_at_its_line() {
        let list = read("[TEST-017]\n\"a.rs: x\" = \n");

        assert_eq!(list.faults.len(), 1);
        assert_eq!(list.faults.first().map(|fault| fault.line), Some(2));
    }

    /// A key is quoted as TOML spells a basic string.
    ///
    /// Scenario: a key that holds a quote and a backslash; and a list with a
    /// table of `PORT-001` whose one key, holding quotes, is written quoted.
    ///
    /// Expected behavior:
    /// - the first key is quoted with its quote and its backslash each escaped;
    /// - the list reads the quoted key back as it was.
    #[test]
    fn a_key_is_quoted_as_toml_spells_a_basic_string() {
        assert_eq!(
            quoted(r#"a.rs: let s = "x\y";"#),
            r#""a.rs: let s = \"x\\y\";""#
        );
        let list = read(&format!(
            "[PORT-001]\n{} = \"kept\"\n",
            quoted("a.rs: \"q\"")
        ));
        assert_eq!(
            list.entries.first().map(|entry| entry.key.as_str()),
            Some("a.rs: \"q\"")
        );
    }
}
