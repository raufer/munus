// SPDX-License-Identifier: Apache-2.0
//! A held clock's shapes as they travel: the examples of a move and of its answer, and the
//! compatibility rule on their schemas.

use munus_wire::{Advance, Advanced};
use serde_json::json;

use crate::fixtures::{newer_written_back, refused, written_back, written_by_the_library};
use crate::shapes::shape_breaks;

const ADVANCE_VALID: &str = include_str!("../../fixtures/advance/valid.ndjson");
const ADVANCE_NEWER: &str = include_str!("../../fixtures/advance/newer.json");
const ADVANCE_INVALID: &str = include_str!("../../fixtures/advance/invalid.json");
const ADVANCED_VALID: &str = include_str!("../../fixtures/advanced/valid.ndjson");
const ADVANCED_NEWER: &str = include_str!("../../fixtures/advanced/newer.json");
const ADVANCED_INVALID: &str = include_str!("../../fixtures/advanced/invalid.json");

written_by_the_library!(Advance, Advanced);

/// Every valid move of a held clock and every valid answer is written back byte for byte, its time
/// as it came.
///
/// Scenario: the moves that every language reads as valid, one a line: to 120, to 0, and to the
/// largest time of 64 bits; and the answers: 120 and 0 (§1.1).
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - the moves are to 120, 0 and 18446744073709551615, and the answers 120 and 0.
#[test]
fn every_valid_move_and_answer_of_a_held_clock_is_written_back_byte_for_byte() {
    let moves: Vec<Advance> = written_back(ADVANCE_VALID).unwrap();
    let answers: Vec<Advanced> = written_back(ADVANCED_VALID).unwrap();

    let to: Vec<u64> = moves.iter().map(|advance| advance.to.get()).collect();
    let now: Vec<u64> = answers.iter().map(|advanced| advanced.now.get()).collect();
    assert_eq!(to, [120, 0, u64::MAX]);
    assert_eq!(now, [120, 0]);
}

/// A newer move or answer is written back without what it added, and an invalid one is refused in
/// the words its example states.
///
/// Scenario: a move and an answer each with a field this version does not know; and the moves and
/// answers that every language must refuse, each with `because` and `rust`: no time, a time given
/// as a JSON number, a negative one, a list, and a time with a leading zero.
///
/// Expected behavior:
/// - each newer line is read, and written back as its line written back: one of each;
/// - each invalid example is refused for its reason: four moves and two answers.
#[test]
fn a_newer_move_is_written_back_without_what_it_added_and_an_invalid_one_refused() {
    assert_eq!(newer_written_back::<Advance>(ADVANCE_NEWER), Ok(1));
    assert_eq!(newer_written_back::<Advanced>(ADVANCED_NEWER), Ok(1));
    assert_eq!(refused::<Advance>(ADVANCE_INVALID), Ok(4));
    assert_eq!(refused::<Advanced>(ADVANCED_INVALID), Ok(2));
}

/// A held clock's schemas change only in a way that an older client can read (OUT-003).
///
/// Scenario: the schemas that the types of a move and of its answer derive, each held by the
/// crate's one compatibility test against itself after one change: the move's `to` made a JSON
/// integer; the answer's `now` no longer required; and an optional field added to each.
///
/// Expected behavior:
/// - the move breaks once, at `to`, whose `type` changed;
/// - the answer breaks once, as `now` is no longer required;
/// - neither added field breaks.
#[test]
fn a_held_clock_s_schemas_change_only_as_an_older_client_reads() {
    let integer = shape_breaks("advance", |schema| {
        schema["properties"]["to"]["type"] = json!("integer");
    })
    .unwrap();
    let optional = shape_breaks("advanced", |schema| {
        schema["required"] = json!([]);
    })
    .unwrap();
    let added = ["advance", "advanced"].map(|name| {
        shape_breaks(name, |schema| {
            schema["properties"]["at"] = json!({ "type": "string" });
        })
        .unwrap()
    });

    assert_eq!(integer.len(), 1, "{integer:?}");
    assert!(integer[0].starts_with("the shape.to:"), "{integer:?}");
    assert_eq!(optional.len(), 1, "{optional:?}");
    assert!(optional[0].contains("`now`"), "{optional:?}");
    assert_eq!(added, [Vec::<String>::new(), Vec::new()]);
}
