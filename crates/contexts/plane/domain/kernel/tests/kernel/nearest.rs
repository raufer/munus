// SPDX-License-Identifier: Apache-2.0
//! The nearest valid values to one that missed (§8.1), held to a table of known answers, and
//! the canonical form they are found by.

use munus_kernel::admit::nearest::{canonical, nearest};
use munus_kernel::shape::ledger::Name;

/// Each name of `names`, as names.
fn names(names: &[&str]) -> Vec<Name> {
    names.iter().map(|name| Name((*name).to_owned())).collect()
}

/// The nearest valid values are those of the table of known answers, which the reference
/// model's own function gives for the same names.
///
/// Scenario: a table of a value that missed and the values that were valid, with the nearest
/// that the model's function finds among them by §8.1's rule (canonical form, similarity of at
/// least 0.6, at most three, the most similar first). What varies is the case: several near, of
/// which three are given and the equally similar come in the model's order; none near; two of one
/// canonical form; separators and case; a ratio of exactly 0.6 and one below it; a name that is a
/// final `s` alone; seats' addresses; blocks that match apart; nothing valid; and spaces in the
/// value that missed.
///
/// Expected behavior:
/// - each case gives the model's nearest values, in the model's order.
#[test]
fn the_nearest_valid_values_are_those_the_model_finds() {
    let cases: [(&str, &[&str], &[&str]); 11] = [
        (
            "hold-50",
            &["hold-5", "hold-6", "hold-7", "hold-8"],
            &["hold-5", "hold-8", "hold-7"],
        ),
        ("b99", &["hold-5", "hold-6"], &[]),
        ("hold-5s", &["hold-5", "Hold_5"], &["Hold_5"]),
        (
            "Review/Spaces",
            &["review-space", "kit/review/space", "rev"],
            &["review-space", "kit/review/space"],
        ),
        (
            "team",
            &["teams", "tea", "steam", "cream"],
            &["teams", "steam", "tea"],
        ),
        ("abcde", &["abcxy", "abxyz"], &["abcxy"]),
        ("s", &["", "x"], &[""]),
        (
            "work/agent/ana",
            &["work/agent/anna", "work/agent/bo", "work/review/ana"],
            &["work/agent/anna", "work/agent/bo", "work/review/ana"],
        ),
        ("abxcdab", &["abyab", "cdab", "xab"], &["cdab", "abyab"]),
        ("hold-1", &[], &[]),
        (
            "HOLD 12",
            &["hold-12", "hold-21", "hold-1", "hold-2"],
            &["hold-12", "hold-2", "hold-1"],
        ),
    ];

    for (missed, valid, found) in cases {
        assert_eq!(
            nearest(&Name(missed.to_owned()), &names(valid)),
            names(found),
            "{missed}"
        );
    }
}

/// A name of 200 characters or more is matched as the text says, where the model's library
/// would set its frequent characters aside.
///
/// Scenario: a value that missed of 220 characters, `xy` said 110 times, and one valid value
/// that is the same with a `q` in its middle. By the text the two are near, at a ratio above
/// 0.99; the model's library, which sets aside each character frequent in a name of 200 or more,
/// finds them at below 0.5 (§8.1).
///
/// Expected behavior:
/// - the valid value is the nearest.
#[test]
fn a_name_of_two_hundred_characters_or_more_is_matched_as_the_text_says() {
    let missed = "xy".repeat(110);
    let valid = format!("{}q{}", "xy".repeat(55), "xy".repeat(55));

    assert_eq!(
        nearest(&Name(missed), &names(&[valid.as_str()])),
        names(&[valid.as_str()])
    );
}

/// A canonical form is the name in lower case, its separators removed, and one final `s`.
///
/// Scenario: §8.1's canonical form of six names: `Not-Found`; `a.b/c d_e-f`, with each of the
/// five separators; `legal holds`; `s`, a final `s` alone; `ss`; and `Hold_5S`.
///
/// Expected behavior:
/// - they are `notfound`, `abcdef`, `legalhold`, the empty name, `s` and `hold5`.
#[test]
fn a_canonical_form_is_in_lower_case_without_separators_or_one_final_s() {
    let forms: Vec<String> = [
        "Not-Found",
        "a.b/c d_e-f",
        "legal holds",
        "s",
        "ss",
        "Hold_5S",
    ]
    .iter()
    .map(|name| canonical(name))
    .collect();

    assert_eq!(forms, ["notfound", "abcdef", "legalhold", "", "s", "hold5"]);
}
