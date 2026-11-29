// SPDX-License-Identifier: Apache-2.0
//! Pages made from the places themselves, for a test's machine: under a
//! first line that holds no place's words, each place of the page on a line
//! of its own, in the order of the places' list.
//!
//! On the tree's own pages several places share a line: the fifth step of
//! `CONTRIBUTING.md` holds four. On these none does, so a refusal that is
//! moved to another place moves its page or its line, and a test that holds
//! where it stands fails.

use xtask::args::land::places::{ALL, Place};

/// The first line of each made page.
const FIRST: &str = "A page made from the places that stand at it.";

/// Returns each page that a place stands at, once, with its made text.
pub fn made() -> Vec<(&'static str, String)> {
    let mut pages: Vec<(&'static str, String)> = Vec::new();
    for place in ALL {
        if pages.iter().all(|(page, _)| *page != place.page) {
            pages.push((place.page, format!("{FIRST}\n")));
        }
        if let Some((_, text)) = pages.iter_mut().find(|(page, _)| *page == place.page) {
            text.push_str(place.words);
            text.push('\n');
        }
    }
    pages
}

/// Returns where `place` stands in its made page, as a finding prints it:
/// `page:line`.
pub fn stands(place: &Place) -> String {
    let line = ALL
        .iter()
        .filter(|other| other.page == place.page)
        .position(|other| other == place)
        .map_or(0, |index| index + 2);
    format!("{}:{line}", place.page)
}
