// SPDX-License-Identifier: Apache-2.0
//! `KNOWN-001`: the list only shrinks. An entry that the base does not hold,
//! or a size raised above the base's, is a finding, unless a commit of the
//! branch carries a `Known-Finding` trailer that names that entry.
//!
//! A trailer names an entry when its value opens with the entry's name: the
//! lint, a space, and the key in TOML's quotes ([`Entry::name`]). The closing
//! quote ends the key, so a name never names two entries; what follows it is
//! the reason.

use crate::finding::Finding;
use crate::known::branch::{KNOWN_FINDING, Trailer};
use crate::known::list::{Entry, List, PATH};

/// The id of an entry that the list gains without a trailer that names it.
pub const LINT: &str = "KNOWN-001";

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
            (!named(entry, trailers)).then(|| finding(entry, &grown))
        })
        .collect()
}

/// Returns whether a `Known-Finding` trailer names `entry`.
#[must_use]
pub fn named(entry: &Entry, trailers: &[Trailer]) -> bool {
    let name = entry.name();
    trailers
        .iter()
        .any(|trailer| trailer.is(KNOWN_FINDING) && trailer.value.starts_with(&name))
}

fn finding(entry: &Entry, grown: &str) -> Finding {
    Finding::new(
        LINT,
        PATH,
        entry.line,
        &format!(
            "{grown}, and no commit of the branch carries a `{KNOWN_FINDING}` trailer that names it."
        ),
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

    #[test]
    fn an_entry_the_base_holds_at_the_same_size_or_lower_is_no_finding() {
        let lower = "[STRUCT-001]\n\"a.rs\" = { size = 590, reason = \"kept\" }\n";

        assert_eq!(findings(&read(lower), &read(BASE), &[]), []);
        assert_eq!(findings(&read(BASE), &read(BASE), &[]), []);
    }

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
