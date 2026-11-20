// SPDX-License-Identifier: Apache-2.0
//! The names near one that names nothing, found as the specification's §8.1
//! finds them: by canonical form and edit distance, with no model.
//!
//! The canonical form of a name is the name in lower case with its separators
//! (a space, `_` and `-`) and plural endings removed, a plural ending being one
//! `s` at the end of a word. The distance between two canonical forms counts
//! each character inserted, removed or replaced, and each swap of two
//! neighbours, as one. A candidate is near when that distance is at most a
//! third of the asked name's canonical length, and never less than 1
//! ([`near`]), so that one slip is always near and a short name is offered
//! nothing that shares half its letters. The near ones are offered, the nearest first, ties in the order
//! the candidates are given, [`NEAREST`] at most; where none is near, none is,
//! and the caller offers the command that lists what exists.

/// How many near names a refusal offers at most.
pub(crate) const NEAREST: usize = 3;

/// The greatest distance at which a candidate is near, however short the asked name.
const LEAST: usize = 1;

/// Returns `name` in canonical form: in lower case, without separators or plural endings.
pub(crate) fn canonical(name: &str) -> String {
    name.to_lowercase()
        .split([' ', '_', '-'])
        .map(|word| {
            word.strip_suffix('s')
                .filter(|stem| !stem.is_empty())
                .unwrap_or(word)
        })
        .collect()
}

/// Returns the distance between `left` and `right`, in characters: an
/// insertion, a removal, a replacement, or a swap of two neighbours, each one.
///
/// It keeps the two rows before the one it writes, and no more.
pub(crate) fn distance(left: &str, right: &str) -> usize {
    let right: Vec<char> = right.chars().collect();
    let mut two_back: Vec<usize> = Vec::new();
    let mut one_back: Vec<usize> = (0..=right.len()).collect();
    let mut previous_left: Option<char> = None;
    for (row, here) in left.chars().enumerate() {
        let mut current = Vec::with_capacity(right.len() + 1);
        current.push(row + 1);
        let mut previous_right: Option<char> = None;
        for (column, &there) in right.iter().enumerate() {
            let replace = one_back
                .get(column)
                .map_or(usize::MAX, |cell| cell + usize::from(here != there));
            let remove = one_back.get(column + 1).map_or(usize::MAX, |cell| cell + 1);
            let insert = current.last().map_or(usize::MAX, |cell| cell + 1);
            let mut best = replace.min(remove).min(insert);
            if here != there && previous_left == Some(there) && previous_right == Some(here) {
                let swap = column.checked_sub(1).and_then(|cell| two_back.get(cell));
                best = best.min(swap.map_or(usize::MAX, |cell| cell + 1));
            }
            current.push(best);
            previous_right = Some(there);
        }
        two_back = std::mem::replace(&mut one_back, current);
        previous_left = Some(here);
    }
    one_back.last().copied().unwrap_or(0)
}

/// Returns the greatest distance at which a candidate is near `asked`, a name in canonical form.
pub(crate) fn near(asked: &str) -> usize {
    (asked.chars().count() / 3).max(LEAST)
}

/// Returns at most [`NEAREST`] of `candidates` near `asked`, the nearest
/// first; a candidate given twice counts once, at its first place. None when
/// none is near.
pub(crate) fn nearest<'c>(
    asked: &str,
    candidates: impl IntoIterator<Item = &'c str>,
) -> Vec<&'c str> {
    let asked = canonical(asked);
    let bound = near(&asked);
    let mut seen: Vec<&str> = Vec::new();
    for candidate in candidates {
        if !seen.contains(&candidate) {
            seen.push(candidate);
        }
    }
    let mut ranked: Vec<(usize, usize, &str)> = seen
        .into_iter()
        .enumerate()
        .map(|(order, candidate)| (distance(&asked, &canonical(candidate)), order, candidate))
        .filter(|(far, _, _)| *far <= bound)
        .collect();
    ranked.sort_unstable();
    ranked
        .into_iter()
        .take(NEAREST)
        .map(|(_, _, candidate)| candidate)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{canonical, distance, near, nearest};

    /// A canonical form drops case, separators, and one plural `s` from each word.
    ///
    /// Scenario: the command line's own canonical form, which lowers the case, takes out spaces,
    /// `_` and `-`, and drops one final `s` from each word longer than it, taken of five names:
    /// `Not-Found`, `unknown_names`, `legal holds`, `--humn` and `s`, a word that is its ending
    /// alone.
    ///
    /// Expected behavior:
    /// - `Not-Found` is `notfound`;
    /// - `unknown_names` is `unknownname`;
    /// - `legal holds` is `legalhold`;
    /// - `--humn` is `humn`;
    /// - `s` stays `s`.
    #[test]
    fn a_canonical_form_drops_case_separators_and_one_plural_s_a_word() {
        assert_eq!(canonical("Not-Found"), "notfound");
        assert_eq!(canonical("unknown_names"), "unknownname");
        assert_eq!(canonical("legal holds"), "legalhold");
        assert_eq!(canonical("--humn"), "humn");
        assert_eq!(canonical("s"), "s");
    }

    /// The distance counts each insertion, removal, replacement and swap of neighbours as one.
    ///
    /// Scenario: the command line's own edit distance, taken between pairs of texts: two empty
    /// texts, a name and itself, names one replacement, one insertion or one swap apart, an
    /// empty text and a text of three characters each way, `kitten` and `sitting`, and `ca` and
    /// `abc`.
    ///
    /// Expected behavior:
    /// - two empty texts, and `grant` and itself, are 0 apart;
    /// - `grant` and `grand`, `gran` and `grant`, `refsued` and `refused`, and `humna` and
    ///   `human` are each 1 apart;
    /// - the empty text and `abc` are 3 apart, either way round;
    /// - `kitten` and `sitting` are 3 apart;
    /// - `ca` and `abc` are 3 apart.
    #[test]
    fn the_distance_counts_inserts_removals_replacements_and_swaps() {
        assert_eq!(distance("", ""), 0);
        assert_eq!(distance("grant", "grant"), 0);
        assert_eq!(distance("grant", "grand"), 1);
        assert_eq!(distance("gran", "grant"), 1);
        assert_eq!(distance("refsued", "refused"), 1);
        assert_eq!(distance("humna", "human"), 1);
        assert_eq!(distance("", "abc"), 3);
        assert_eq!(distance("abc", ""), 3);
        assert_eq!(distance("kitten", "sitting"), 3);
        assert_eq!(distance("ca", "abc"), 3);
    }

    /// A candidate is near within a third of the asked name's length, and never less than one.
    ///
    /// Scenario: the command line's own bound of nearness, a third of the asked name's length
    /// in canonical form and never less than 1, taken for names in canonical form of 2, 4, 10
    /// and 12 characters.
    ///
    /// Expected behavior:
    /// - `ad` and `seat` are given a bound of 1;
    /// - `frobnicate` is given 3;
    /// - `abcdefghijkl` is given 4.
    #[test]
    fn a_candidate_is_near_within_a_third_of_the_asked_length_and_never_less_than_one() {
        assert_eq!(near("ad"), 1);
        assert_eq!(near("seat"), 1);
        assert_eq!(near("frobnicate"), 3);
        assert_eq!(near("abcdefghijkl"), 4);
    }

    /// The near names come nearest first.
    ///
    /// Scenario: as the command line offers near names, within its own bound of nearness, the candidates `code`, `grant`,
    /// `grade`, `grand` and `brief`, asked for `grnt`, `Grants` and `grade`.
    ///
    /// Expected behavior:
    /// - `grnt` is offered `grant` alone;
    /// - `Grants` is offered `grant`, then `grand`;
    /// - `grade` is offered `grade` alone.
    #[test]
    fn the_near_come_by_distance_then_by_order_and_three_at_most() {
        let candidates = ["code", "grant", "grade", "grand", "brief"];
        assert_eq!(nearest("grnt", candidates), ["grant"]);
        assert_eq!(nearest("Grants", candidates), ["grant", "grand"]);
        assert_eq!(nearest("grade", candidates), ["grade"]);
    }

    /// A name far from every candidate is offered none.
    ///
    /// Scenario: as the command line offers near names, within its own bound of nearness, five names, each asked among its
    /// own candidates: `zzzzqqqqxxxx` among `describe`, `grant` and `refused`; `seat` among
    /// `seam`, `sealed` and `grant`; `refusd` among `refused`, `sealed` and `not_found`;
    /// `--frobnicate` and `--humna` among `--help` and `--human`.
    ///
    /// Expected behavior:
    /// - `zzzzqqqqxxxx` is offered none;
    /// - `seat` is offered `seam` alone;
    /// - `refusd` is offered `refused` alone;
    /// - `--frobnicate` is offered none;
    /// - `--humna` is offered `--human` alone.
    #[test]
    fn a_name_far_from_every_candidate_is_offered_none() {
        assert_eq!(
            nearest("zzzzqqqqxxxx", ["describe", "grant", "refused"]),
            Vec::<&str>::new()
        );
        assert_eq!(nearest("seat", ["seam", "sealed", "grant"]), ["seam"]);
        assert_eq!(
            nearest("refusd", ["refused", "sealed", "not_found"]),
            ["refused"]
        );
        assert_eq!(
            nearest("--frobnicate", ["--help", "--human"]),
            Vec::<&str>::new()
        );
        assert_eq!(nearest("--humna", ["--help", "--human"]), ["--human"]);
    }

    /// No more than three names are offered, however many are near.
    ///
    /// Scenario: as the command line offers near names, within its own bound of nearness, six candidates of two letters,
    /// `ab` to `ag`, each one replacement from the asked name `ax`.
    ///
    /// Expected behavior:
    /// - `ax` is offered `ab`, `ac` and `ad`, the first three in the candidates' order;
    /// - `NEAREST` is 3.
    #[test]
    fn no_more_than_three_names_are_offered_however_many_are_near() {
        let candidates = ["ab", "ac", "ad", "ae", "af", "ag"];
        assert_eq!(nearest("ax", candidates), ["ab", "ac", "ad"]);
        assert_eq!(super::NEAREST, 3);
    }

    /// A short name is offered no word that shares half its letters.
    ///
    /// Scenario: as the command line offers near names, within its own bound of nearness, which is 1 for a name of up to five
    /// characters, the candidates `card`, `door`, `turn`, `seam` and `sealed`; asked, a table
    /// of short names that share half their letters with one of them, `ad`, `do`, `un`, `am`,
    /// `read` and `send`, what varies being the name; and `cards`.
    ///
    /// Expected behavior:
    /// - each name of the table is offered none;
    /// - `cards` is offered `card` alone.
    #[test]
    fn a_short_name_is_offered_no_word_that_shares_half_its_letters() {
        let words = ["card", "door", "turn", "seam", "sealed"];
        for asked in ["ad", "do", "un", "am", "read", "send"] {
            assert_eq!(nearest(asked, words), Vec::<&str>::new(), "{asked}");
        }
        assert_eq!(nearest("cards", words), ["card"]);
    }

    /// A name in another spelling is nearest, at distance nought.
    ///
    /// Scenario: as the command line offers near names, within its own bound of nearness, `not-found` asked among `generic`,
    /// `not_found` and `usage`.
    ///
    /// Expected behavior:
    /// - it is offered `not_found` alone.
    #[test]
    fn a_name_in_another_spelling_is_nearest_at_distance_nought() {
        assert_eq!(
            nearest("not-found", ["generic", "not_found", "usage"]),
            ["not_found"]
        );
    }

    /// A candidate given twice counts once, at its first place.
    ///
    /// Scenario: as the command line offers near names, within its own bound of nearness, `refuse` asked among `refused`,
    /// `x` and `refused` again.
    ///
    /// Expected behavior:
    /// - it is offered `refused` once, and nothing else.
    #[test]
    fn a_candidate_given_twice_counts_once_at_its_first_place() {
        assert_eq!(nearest("refuse", ["refused", "x", "refused"]), ["refused"]);
    }
}
