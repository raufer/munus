// SPDX-License-Identifier: Apache-2.0
//! `KNOWN-001`: the list only shrinks. An entry that the base does not hold,
//! or a size raised above the base's, is a finding, unless a commit of the
//! branch carries a `Known-Finding` trailer that names that entry.
//!
//! A trailer names an entry when its value opens with the entry's name, byte
//! for byte: the lint, a space, and the key in TOML's quotes
//! ([`Entry::name`]). The closing quote ends the key, so a name never names
//! two entries; what follows it is the reason, and a trailer with none admits
//! nothing ([`branch::named`]).

use crate::finding::Finding;
use crate::finding::lints::House;
use crate::known::branch::{self, KNOWN_FINDING, Spelling, Trailer};
use crate::known::list::{Entry, List, PATH};

/// The id of an entry that the list gains without a trailer that names it.
pub const LINT: House = House::Known001;

/// Returns a finding for each entry of `head` that the base's list lacks, or
/// whose size it raises, and that no trailer of `trailers` names.
#[must_use]
pub fn findings(head: &List, base: &List, trailers: &[Trailer]) -> Vec<Finding> {
    head.entries
        .iter()
        .filter_map(|entry| {
            let before = base
                .entries
                .iter()
                .find(|was| was.lint == entry.lint && was.key == entry.key);
            let grown = match (before, entry.size) {
                (None, _) => format!("The change adds the entry `{}` to `{PATH}`", entry.name()),
                (Some(was), Some(size)) if was.size.is_some_and(|was| size > was) => format!(
                    "The change raises the size that the entry `{}` admits from {} to {size}",
                    entry.name(),
                    was.size.unwrap_or_default()
                ),
                (Some(_), _) => return None,
            };
            let named = branch::named(trailers, KNOWN_FINDING, &entry.name(), Spelling::Exact);
            branch::unanswered(named, KNOWN_FINDING)
                .map(|unanswered| finding(entry, &format!("{grown}, and {unanswered}.")))
        })
        .collect()
}

fn finding(entry: &Entry, what: &str) -> Finding {
    Finding::new(
        LINT,
        PATH,
        entry.line,
        what,
        &format!(
            "Fix the finding and drop the entry, or add the trailer `{KNOWN_FINDING}: {} <reason>` to a commit of the branch.",
            entry.name()
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::findings;
    use crate::known::branch::Trailer;
    use crate::known::list::read;

    fn trailer(value: &str) -> Trailer {
        Trailer {
            key: "Known-Finding".to_owned(),
            value: value.to_owned(),
        }
    }

    const BASE: &str = "[STRUCT-001]\n\"a.rs\" = { size = 600, reason = \"kept\" }\n";

    const HEAD: &str = "[STRUCT-001]\n\"a.rs\" = { size = 640, reason = \"kept\" }\n\"b.rs\" = { size = 510, reason = \"kept\" }\n\n[TEST-017]\n\"c.rs: fn f() {\" = \"kept\"\n";

    /// An entry that the change adds to `known.toml`, and a size it raises, are
    /// each a finding when no trailer names it.
    ///
    /// Scenario: a `known.toml` whose base admits `a.rs` under `STRUCT-001` at
    /// a size of 600, and whose change raises that size to 640, at line 2, adds
    /// `b.rs` under `STRUCT-001`, at line 3, and adds a key under `TEST-017`,
    /// at line 6; and no commit of the branch carries a trailer.
    ///
    /// Expected behavior:
    /// - the findings are, in order, each message asserted whole: at line 2,
    ///   the change raises the size that `STRUCT-001 "a.rs"` admits from 600 to
    ///   640; at line 3, it adds the entry `STRUCT-001 "b.rs"` to `known.toml`;
    ///   at line 6, it adds the entry of `TEST-017`; each saying that no commit
    ///   of the branch carries a `Known-Finding` trailer that names it.
    #[test]
    fn a_new_entry_and_a_raised_size_are_findings_without_a_trailer() {
        let found: Vec<String> = findings(&read(HEAD), &read(BASE), &[])
            .iter()
            .map(|found| format!("{}: {}", found.line, found.message))
            .collect();

        assert_eq!(
            found,
            [
                "2: The change raises the size that the entry `STRUCT-001 \"a.rs\"` admits from 600 to 640, and no commit of the branch carries a `Known-Finding` trailer that names it.",
                "3: The change adds the entry `STRUCT-001 \"b.rs\"` to `known.toml`, and no commit of the branch carries a `Known-Finding` trailer that names it.",
                "6: The change adds the entry `TEST-017 \"c.rs: fn f() {\"` to `known.toml`, and no commit of the branch carries a `Known-Finding` trailer that names it.",
            ]
        );
    }

    /// A `Known-Finding` trailer admits the entry it names, and no other.
    ///
    /// Scenario: the same change, with three `Known-Finding` trailers on the
    /// branch: one that names `STRUCT-001 "b.rs"`; one that names under
    /// `TEST-017` a key that is only the start of the added one; and one that
    /// names `a.rs` under another lint.
    ///
    /// Expected behavior:
    /// - the findings are at lines 2 and 6 alone: the raised size and the entry
    ///   of `TEST-017` stay, and the entry `b.rs` is admitted.
    #[test]
    fn a_trailer_admits_the_entry_it_names_and_no_other() {
        let trailers = [
            trailer("STRUCT-001 \"b.rs\" the parser's table, split in its own change"),
            // Names `c.rs: fn f`, a key that is a prefix of the listed one.
            trailer("TEST-017 \"c.rs: fn f\" a prefix of the key"),
            // The right key under another lint.
            trailer("PORT-001 \"a.rs\" another lint"),
        ];
        let lines: Vec<u32> = findings(&read(HEAD), &read(BASE), &trailers)
            .iter()
            .map(|found| found.line)
            .collect();

        assert_eq!(lines, [2, 6]);
    }

    /// An entry that the base holds, at the same size or a lower one, is no
    /// finding.
    ///
    /// Scenario: a `known.toml` whose base admits `a.rs` under `STRUCT-001` at
    /// a size of 600, and a change that lowers it to 590; then a change that
    /// leaves it as it is.
    ///
    /// Expected behavior:
    /// - the lowered size gives no finding;
    /// - the unchanged entry gives no finding.
    #[test]
    fn an_entry_the_base_holds_at_the_same_size_or_lower_is_no_finding() {
        let lower = "[STRUCT-001]\n\"a.rs\" = { size = 590, reason = \"kept\" }\n";

        assert_eq!(findings(&read(lower), &read(BASE), &[]), []);
        assert_eq!(findings(&read(BASE), &read(BASE), &[]), []);
    }

    /// A trailer that names the entry and gives no reason admits nothing.
    ///
    /// Scenario: the change adds `b.rs` under `STRUCT-001`, and the branch's
    /// trailers name it twice: once alone, once with the fix's own
    /// `<reason>`.
    ///
    /// Expected behavior:
    /// - the finding at line 3 is still reported, and says that the
    ///   `Known-Finding` trailer that names it gives no reason.
    #[test]
    fn a_trailer_that_gives_no_reason_admits_nothing() {
        let head = "[STRUCT-001]\n\"a.rs\" = { size = 600, reason = \"kept\" }\n\"b.rs\" = { size = 510, reason = \"kept\" }\n";
        let trailers = [
            trailer("STRUCT-001 \"b.rs\""),
            trailer("STRUCT-001 \"b.rs\" <reason>"),
        ];

        let found: Vec<String> = findings(&read(head), &read(BASE), &trailers)
            .iter()
            .map(|found| format!("{}: {}", found.line, found.message))
            .collect();

        assert_eq!(
            found,
            [
                "3: The change adds the entry `STRUCT-001 \"b.rs\"` to `known.toml`, and the `Known-Finding` trailer that names it gives no reason."
            ]
        );
    }

    /// An entry is the base's only when the base holds its lint and its key
    /// together.
    ///
    /// Scenario: a base whose list holds the key `c.rs: fn f() {` under
    /// `PORT-001`, and a change that lists the same key under `TEST-017`.
    ///
    /// Expected behavior:
    /// - the entry of `TEST-017` is added: one finding, at its line 2.
    #[test]
    fn an_entry_is_the_base_s_only_with_its_lint_and_its_key_together() {
        let base = "[PORT-001]\n\"c.rs: fn f() {\" = \"kept\"\n";
        let head = "[TEST-017]\n\"c.rs: fn f() {\" = \"kept\"\n";

        let lines: Vec<u32> = findings(&read(head), &read(base), &[])
            .iter()
            .map(|found| found.line)
            .collect();

        assert_eq!(lines, [2]);
    }

    /// The trailer that the fix prints admits the entry it was printed for,
    /// whatever white space its key holds.
    ///
    /// Scenario: the change adds a key under `TEST-017` that holds two spaces
    /// in a row, a tab and a no-break space; the finding is printed as a line
    /// whose white space is folded, and a commit carries the trailer that its
    /// fix prints, with a reason.
    ///
    /// Expected behavior:
    /// - the printed trailer holds no run of white space, no tab and no
    ///   no-break space;
    /// - it admits the entry: no finding is left.
    #[test]
    fn the_printed_trailer_admits_its_entry_whatever_white_space_its_key_holds() {
        let head = "[TEST-017]\n\"c.rs: fn  f(a:\\tu8,\\u00A0b: u8) {\" = \"kept\"\n";
        let printed = findings(&read(head), &read(""), &[])
            .first()
            .map_or_default(ToString::to_string)
            .split_whitespace()
            .collect::<Vec<&str>>()
            .join(" ");
        let fix = printed
            .split("`Known-Finding: ")
            .nth(1)
            .and_then(|rest| rest.split(" <reason>`").next())
            .unwrap_or_default()
            .to_owned();

        assert!(
            !fix.is_empty()
                && !fix.contains("  ")
                && !fix.contains('\t')
                && !fix.contains('\u{a0}'),
            "{fix}"
        );
        assert_eq!(
            findings(
                &read(head),
                &read(""),
                &[trailer(&format!("{fix} kept for the case"))]
            ),
            []
        );
    }

    /// The fix of an added entry prints the trailer that would name it.
    ///
    /// Scenario: the same change, against a base that holds every entry of the
    /// change but the key of `TEST-017`, which it holds for another file.
    ///
    /// Expected behavior:
    /// - the first finding's fix is
    ///   ``Fix the finding and drop the entry, or add the trailer `Known-Finding: TEST-017 "c.rs: fn f() {" <reason>` to a commit of the branch.``.
    #[test]
    fn the_fix_prints_the_trailer_that_would_name_the_entry() {
        let found = findings(
            &read(HEAD),
            &read(HEAD.replace("c.rs", "d.rs").as_str()),
            &[],
        );

        assert_eq!(
            found.first().map(|found| found.fix.as_str()),
            Some(
                "Fix the finding and drop the entry, or add the trailer `Known-Finding: TEST-017 \"c.rs: fn f() {\" <reason>` to a commit of the branch."
            )
        );
    }
}
