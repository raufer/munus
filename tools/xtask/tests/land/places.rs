// SPDX-License-Identifier: Apache-2.0
//! The places of the refusals, held to the pages of the tree: every place
//! that a refusal of `land` or of the guard stands at holds its words on a
//! line of its page, and a refusal of `land` stands at that line; and the
//! standard's words on a record's first line are the grammar `land` reads.
//!
//! The pages are read from the tree itself, as the test of the lints'
//! registry reads the files it names.

use std::path::{Path, PathBuf};

use xtask::args::land::STANDARD;
use xtask::args::land::places::{A_DRAFT, ALL, line_of};
use xtask::args::land::record::{OPENS, named};
use xtask::finding::Exit;
use xtask::system::{OsSystem, System};

use crate::fake::run;
use crate::{LAND, Viewed, key, landable};

/// Returns the repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every place of a refusal holds its words on a line of its page.
///
/// Scenario: each place that a refusal of `land` or of the guard before a
/// shell command stands at, with its page read from the tree.
///
/// Expected behavior:
/// - each page is in the tree, and holds its place's words on a line.
#[test]
fn every_place_of_a_refusal_holds_its_words_on_a_line_of_its_page() {
    for place in ALL {
        let text = OsSystem.read(&root().join(place.page)).unwrap_or_default();

        assert!(
            line_of(&text, place.words).is_some(),
            "`{}` holds `{}` on no line",
            place.page,
            place.words
        );
    }
}

/// A refusal of `land` stands at the line of its page that states its rule.
///
/// Scenario: a draft, on a machine whose checkout holds the tree's own
/// `CONTRIBUTING.md`.
///
/// Expected behavior:
/// - `land` exits 1 with one finding, at the line of that page which says
///   how long a pull request is a draft, a line after the first;
/// - nothing is merged.
#[test]
fn a_refusal_of_land_stands_at_the_line_of_its_page_that_states_its_rule() {
    let text = OsSystem
        .read(&root().join(A_DRAFT.page))
        .unwrap_or_default();
    let line = line_of(&text, A_DRAFT.words).unwrap_or_default();
    let viewed = Viewed {
        draft: true,
        ..Viewed::default()
    };
    let fake = landable()
        .with_file(&format!("/r/{}", A_DRAFT.page), &text)
        .answering(key::VIEW, viewed.printed());

    let run = run(LAND, &fake);

    assert!(line > 1, "{line}");
    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out.len(), 1, "{:?}", run.out);
    assert!(
        run.out[0].starts_with(&format!(
            "[land] CONTRIBUTING.md:{line}: The pull request #12 is a draft. — fix: "
        )),
        "{:?}",
        run.out
    );
    assert!(!fake.ran(key::MERGE));
}

/// The standard and `land` give a record's first line one grammar.
///
/// Scenario: the paragraph of `docs/review.md` on a record's first line,
/// read from the tree; and first lines made by its words: the opening
/// words and a full id alone, in a code span, and with free text after it;
/// the id in upper case; and the id one character short.
///
/// Expected behavior:
/// - the page gives the opening words that `land` reads a record by, an id
///   of forty hexadecimal characters in lower case, alone or in a code
///   span, and a rest of the line that is free;
/// - `land` reads each of the first three lines as naming the id, and the
///   last two as naming nothing.
#[test]
fn the_standard_and_land_give_a_record_s_first_line_one_grammar() {
    let page = OsSystem.read(&root().join(STANDARD)).unwrap_or_default();
    let said = page
        .lines()
        .find(|line| line.starts_with("A record's first line is"))
        .unwrap_or_default();
    let id = "0123456789abcdef0123456789abcdef01234567";

    assert!(
        said.contains(&format!("is `{}`", OPENS.trim_end())),
        "{said}"
    );
    assert!(said.contains("forty hexadecimal characters in lower case"));
    assert!(said.contains("alone or in a code span"));
    assert!(said.contains("the rest of the line is free"));
    assert_eq!(named(&format!("{OPENS}{id}")), Some(id));
    assert_eq!(named(&format!("{OPENS}`{id}`")), Some(id));
    assert_eq!(
        named(&format!("{OPENS}`{id}`, read by a reader.")),
        Some(id)
    );
    assert_eq!(named(&format!("{OPENS}{}", id.to_uppercase())), None);
    assert_eq!(
        named(&format!("{OPENS}{}", id.get(..39).unwrap_or_default())),
        None
    );
}
