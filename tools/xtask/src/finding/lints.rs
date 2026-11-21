// SPDX-License-Identifier: Apache-2.0
//! Every lint of the tool's own, each with its entry: the rule in one
//! sentence, its reason in one clause, the general fix, what holds it, and a
//! case that must fail.
//!
//! A lint is a rule of the house, with an id such as `MAP-002` ([`House`]),
//! or a stage's own id, such as `gen` ([`Staged`]). A finding of the tool's
//! own is made from one of them, so an id that no entry holds does not
//! compile; another tool's code is a [`crate::finding::Code::Foreign`] and
//! has no entry. Each kind is one list, written once by `registered!`, from
//! which its enum, its `ALL` and its entries all come.
//!
//! The fix of a finding stays where the finding is given, since it names the
//! crate or the path; an entry's fix is the general move. An id that one
//! structural rule holds alone takes that rule's `note` as its fix
//! ([`Fix::Note`]), read from the rule's file. The tests of
//! `tools/xtask/tests/lints/` hold that each entry's case gives its id, that
//! what holds it exists, and that every structural rule's lint is an entry.

/// Holds what the registry says of one lint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The id a finding prints.
    pub id: &'static str,
    /// The rule, in one sentence.
    pub rule: &'static str,
    /// Why the rule holds, in one clause.
    pub reason: &'static str,
    /// The general move that mends a finding of it.
    pub fix: Fix,
    /// The files that hold it, from the repository's root, the first where
    /// its finding is given.
    pub held: &'static [&'static str],
    /// A case that must fail, from the repository's root: a recorded run
    /// (`.txt`), a structural rule's cases (`-test.yml`), or a test, as
    /// `<file>::<test>`.
    pub case: &'static str,
    /// The code its findings print, where another tool gives them: the
    /// house's rule is that tool's lint, configured to hold it.
    pub shown: Option<&'static str>,
}

/// Names where an entry's fix is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    /// Written in the entry.
    Said(&'static str),
    /// The `note` of the one structural rule that holds the lint: the rule's
    /// whole file.
    Note(&'static str),
}

impl Fix {
    /// Returns the fix's text: the entry's own, or the rule's `note` with
    /// any quotes YAML puts around it.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Said(text) => text,
            Self::Note(rule) => rule
                .lines()
                .find_map(|line| line.strip_prefix("note: "))
                .map_or("", |note| {
                    let note = note.trim();
                    note.strip_prefix('\'')
                        .and_then(|inner| inner.strip_suffix('\''))
                        .unwrap_or(note)
                }),
        }
    }
}

/// Writes one kind of lint from one list: its enum, with a variant for each
/// entry; `ALL`, every variant in the list's order; and `entry`, which
/// matches each variant to its entry.
macro_rules! registered {
    ($(#[$meta:meta])* $kind:ident { $($(#[$doc:meta])* $variant:ident => $entry:expr,)+ }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $kind {
            $($(#[$doc])* $variant,)+
        }

        impl $kind {
            /// Every lint of this kind, in the order the list writes them.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            /// Returns the lint's entry.
            #[must_use]
            pub const fn entry(self) -> &'static Entry {
                match self {
                    $(Self::$variant => {
                        const ENTRY: Entry = $entry;
                        &ENTRY
                    })+
                }
            }

            /// Returns the id that the lint's findings print.
            #[must_use]
            pub const fn id(self) -> &'static str {
                self.entry().id
            }
        }
    };
}

/// Where the recorded cases are, from the repository's root.
macro_rules! case {
    ($path:literal) => {
        concat!("tools/xtask/tests/verify/cases/", $path)
    };
}

/// Where the structural rules are, from the repository's root.
macro_rules! rule {
    ($name:literal) => {
        concat!("tools/xtask/src/rules/ast-grep/rules/", $name, ".yml")
    };
}

/// Where a structural rule's cases are, from the repository's root.
macro_rules! rule_cases {
    ($name:literal) => {
        concat!("tools/xtask/src/rules/ast-grep/tests/", $name, "-test.yml")
    };
}

mod house;
mod staged;

pub use house::House;
pub use staged::Staged;

/// Names a lint of the tool's own: a rule of the house, or a stage's own id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lint {
    /// A rule of the house.
    House(House),
    /// A stage's own id.
    Staged(Staged),
}

impl Lint {
    /// Returns every lint, the house's first, each kind in its list's order.
    pub fn every() -> impl Iterator<Item = Self> {
        House::ALL
            .iter()
            .copied()
            .map(Self::House)
            .chain(Staged::ALL.iter().copied().map(Self::Staged))
    }

    /// Returns the lint whose id is `id`, if an entry holds it.
    #[must_use]
    pub fn find(id: &str) -> Option<Self> {
        Self::every().find(|lint| lint.id() == id)
    }

    /// Returns the lint's entry.
    #[must_use]
    pub const fn entry(self) -> &'static Entry {
        match self {
            Self::House(lint) => lint.entry(),
            Self::Staged(lint) => lint.entry(),
        }
    }

    /// Returns the id that the lint's findings print.
    #[must_use]
    pub const fn id(self) -> &'static str {
        self.entry().id
    }
}

impl From<House> for Lint {
    fn from(lint: House) -> Self {
        Self::House(lint)
    }
}

impl From<Staged> for Lint {
    fn from(lint: Staged) -> Self {
        Self::Staged(lint)
    }
}

#[cfg(test)]
mod tests {
    use super::{Fix, House, Lint, Staged};

    /// No two entries hold one id, and every id is found by its text.
    ///
    /// Scenario: every lint of the registry, the house's and the stages'.
    ///
    /// Expected behavior:
    /// - no id is held by two entries;
    /// - each lint is found again by its id;
    /// - a text that no entry holds finds nothing.
    #[test]
    fn no_two_entries_hold_one_id_and_each_is_found_by_its_text() {
        let mut ids: Vec<&str> = Lint::every().map(Lint::id).collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();

        assert_eq!(ids.len(), count);
        for lint in Lint::every() {
            assert_eq!(Lint::find(lint.id()), Some(lint), "{}", lint.id());
        }
        assert_eq!(Lint::find("MAP-010"), None);
    }

    /// Each entry says its rule, its reason and its fix as full sentences or clauses.
    ///
    /// Scenario: every entry of the registry. What varies is the entry.
    ///
    /// Expected behavior:
    /// - its rule is one sentence: it opens with a capital or with a name in
    ///   backticks, ends with a full stop and holds no second sentence;
    /// - its reason is one clause that opens with "so that" or "because";
    /// - its fix is not empty and ends with a full stop;
    /// - it names at least one file that holds it.
    #[test]
    fn each_entry_says_its_rule_reason_and_fix_in_full() {
        for lint in Lint::every() {
            let entry = lint.entry();
            let first = entry.rule.chars().next();
            assert!(
                first.is_some_and(|first| first.is_uppercase() || first == '`'),
                "{}",
                entry.id
            );
            assert!(entry.rule.ends_with('.'), "{}", entry.id);
            assert!(!entry.rule.contains(". "), "{}", entry.id);
            assert!(
                entry.reason.starts_with("so that ") || entry.reason.starts_with("because "),
                "{}",
                entry.id
            );
            assert!(!entry.reason.ends_with('.'), "{}", entry.id);
            assert!(entry.fix.text().ends_with('.'), "{}", entry.id);
            assert!(!entry.held.is_empty(), "{}", entry.id);
        }
    }

    /// A fix read from a structural rule is its note, without YAML's quotes.
    ///
    /// Scenario: a rule's text whose `note` is in single quotes, one whose
    /// `note` is plain, and a fix written in an entry.
    ///
    /// Expected behavior:
    /// - the quoted note reads without its quotes;
    /// - the plain note reads as written;
    /// - a written fix reads as written.
    #[test]
    fn a_fix_read_from_a_rule_is_its_note_without_quotes() {
        let quoted = "id: X\nnote: 'Remove it, as \"said\".'\nrule:\n";
        let plain = "id: X\nmessage: m\nnote: Pass the value in.\n";

        assert_eq!(Fix::Note(quoted).text(), "Remove it, as \"said\".");
        assert_eq!(Fix::Note(plain).text(), "Pass the value in.");
        assert_eq!(Fix::Said("Run it.").text(), "Run it.");
    }

    /// The two kinds of lint print the ids their entries hold.
    ///
    /// Scenario: the lint of the map's places, and the stage `gen`.
    ///
    /// Expected behavior:
    /// - the first prints `MAP-002`;
    /// - the second prints `gen`.
    #[test]
    fn the_two_kinds_print_the_ids_their_entries_hold() {
        assert_eq!(Lint::from(House::Map002).id(), "MAP-002");
        assert_eq!(Lint::from(Staged::Gen).id(), "gen");
    }
}
