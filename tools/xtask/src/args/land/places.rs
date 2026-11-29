// SPDX-License-Identifier: Apache-2.0
//! The places of the refusals: each a page of the tree, and a few of the
//! page's own words, by which the line that states the rule is found.
//!
//! A refusal of `cargo xtask land`, and one of the guard before a shell
//! command, is a finding at the page that states its rule. The page's name
//! comes from the one home of the pages' names, [`super::STEPS`] and the
//! constants beside it. Its line is found when the refusal is made, in the
//! page as the checkout holds it ([`Pages::line`]): the first line that
//! holds the place's words. Where the page cannot be read, or holds the
//! words on no line, the refusal stands at the page's first line.
//!
//! The words are never printed: a refusal restates no sentence of a page.
//! [`ALL`] lists every place. A test reads each page of the tree and fails
//! where a place's words stand on no line of it, so a page that is reworded
//! fails that test in the change that rewords it.

use std::path::Path;

use crate::ci::WORKFLOW;
use crate::finding::Finding;
use crate::finding::lints::Staged;
use crate::system::System;

use super::{HUB, RULE, STANDARD, STEPS};

/// Names where a rule stands: a page, from the repository's root, and
/// words of that page's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// The page.
    pub page: &'static str,
    /// Words that the line which states the rule holds.
    pub words: &'static str,
}

/// A change reaches `main` by `cargo xtask land`.
pub const BY_LAND: Place = Place {
    page: HUB,
    words: "reaches `main` by `cargo xtask land`",
};

/// A pull request is opened against `main`.
pub const AGAINST_MAIN: Place = Place {
    page: STEPS,
    words: "Open a pull request against `main`",
};

/// How long a pull request is a draft.
pub const A_DRAFT: Place = Place {
    page: STEPS,
    words: "a draft until it has been read",
};

/// What a change from a person outside waits for.
pub const FROM_OUTSIDE: Place = Place {
    page: STEPS,
    words: "change from a person outside waits for the maintainer",
};

/// A pushed branch is never rebased or force-pushed.
pub const NEVER_REBASED: Place = Place {
    page: STEPS,
    words: "never rebased or force-pushed",
};

/// How a pushed branch is brought up to date.
pub const UP_TO_DATE: Place = Place {
    page: STEPS,
    words: "brought up to date by merging `main` into it",
};

/// A record's first line.
pub const THE_RECORD: Place = Place {
    page: STANDARD,
    words: "A record's first line is `Accepted at`",
};

/// The rule that guards `main`, whole.
pub const GUARDS_MAIN: Place = Place {
    page: RULE,
    words: "The rule that guards `main`",
};

/// A change arrives by pull request.
pub const BY_PULL_REQUEST: Place = Place {
    page: RULE,
    words: "A change arrives by pull request",
};

/// An agent approves no review.
pub const NO_APPROVAL: Place = Place {
    page: RULE,
    words: "An agent approves no review",
};

/// The one required check, where the workflow makes its job.
pub const THE_CHECK: Place = Place {
    page: WORKFLOW,
    words: "  ci-ok:",
};

/// Every place that a refusal of `land` or of the guard stands at.
pub const ALL: [Place; 11] = [
    BY_LAND,
    AGAINST_MAIN,
    A_DRAFT,
    FROM_OUTSIDE,
    NEVER_REBASED,
    UP_TO_DATE,
    THE_RECORD,
    GUARDS_MAIN,
    BY_PULL_REQUEST,
    NO_APPROVAL,
    THE_CHECK,
];

/// Returns the line of `text`, from 1, that first holds `words`.
#[must_use]
pub fn line_of(text: &str, words: &str) -> Option<u32> {
    text.lines()
        .position(|line| line.contains(words))
        .and_then(|index| u32::try_from(index + 1).ok())
}

/// Reads the pages of the checkout that a command runs in.
#[derive(Clone, Copy)]
pub struct Pages<'a> {
    system: &'a dyn System,
    root: &'a Path,
}

impl<'a> Pages<'a> {
    /// Returns the reader of the pages of the checkout at `root`.
    #[must_use]
    pub fn new(system: &'a dyn System, root: &'a Path) -> Self {
        Self { system, root }
    }

    /// Returns the line of `place`'s page that first holds its words; 1
    /// where the page cannot be read, or holds them on no line.
    #[must_use]
    pub fn line(&self, place: &Place) -> u32 {
        self.system
            .read(&self.root.join(place.page))
            .ok()
            .and_then(|text| line_of(&text, place.words))
            .unwrap_or(1)
    }

    /// Returns a refusal under the id `lint`, at the line of the page that
    /// states its rule, with the move that clears it: the one way a
    /// refusal of either command is placed at a page.
    #[must_use]
    pub fn finding(&self, lint: Staged, place: &Place, what: &str, the_move: &str) -> Finding {
        Finding::new(lint, place.page, self.line(place), what, the_move)
    }
}

#[cfg(test)]
mod tests {
    use super::line_of;

    /// A place's line is the first that holds its words, counted from 1.
    ///
    /// Scenario: a page of four lines whose second and fourth hold the
    /// words "never rebased", and words that no line of it holds.
    ///
    /// Expected behavior:
    /// - the words are found at line 2, the first of the two;
    /// - words on no line are found nowhere.
    #[test]
    fn a_place_s_line_is_the_first_that_holds_its_words_counted_from_1() {
        let page = "# A page\nA branch is never rebased.\n\nNo, never rebased.\n";

        assert_eq!(line_of(page, "never rebased"), Some(2));
        assert_eq!(line_of(page, "force-pushed"), None);
    }
}
