// SPDX-License-Identifier: Apache-2.0
//! The judgment of what is due, over answers built by hand.

use kernel::shape::ledger::Time;
use store::Due;

use super::due;
use crate::fixture::{id, space};

/// Returns an item of what is due.
fn item(s: &str, about: &str, at: u64) -> Due {
    Due {
        space: space(s),
        about: id(about),
        at: Time(at),
    }
}

/// What is due is judged the earliest first and whole, in any order among those due at one time.
///
/// Scenario: what is due held against three items, two of them due at 20: the same three; the
/// two at 20 in the other order; the three latest first; one missing; one more; one at another
/// time; one in another space; and one about another thing.
///
/// Expected behavior:
/// - the same three, and the two at 20 in the other order, are held;
/// - each of the others is found;
/// - what is found of the order names the two items out of it, and what is found of the items
///   names both lists.
#[test]
fn what_is_due_is_judged_the_earliest_first_and_whole() {
    let wanted = [item("a", "x", 10), item("b", "y", 20), item("a", "z", 20)];

    let held = [
        due("what is due", &wanted, &wanted),
        due(
            "what is due",
            &[item("a", "x", 10), item("a", "z", 20), item("b", "y", 20)],
            &wanted,
        ),
    ];
    let found = [
        due(
            "what is due",
            &[item("a", "z", 20), item("b", "y", 20), item("a", "x", 10)],
            &wanted,
        ),
        due("what is due", &wanted[..2], &wanted),
        due(
            "what is due",
            &[
                wanted[0].clone(),
                wanted[1].clone(),
                wanted[2].clone(),
                item("a", "w", 30),
            ],
            &wanted,
        ),
        due(
            "what is due",
            &[item("a", "x", 11), wanted[1].clone(), wanted[2].clone()],
            &wanted,
        ),
        due(
            "what is due",
            &[item("b", "x", 10), wanted[1].clone(), wanted[2].clone()],
            &wanted,
        ),
        due(
            "what is due",
            &[item("a", "v", 10), wanted[1].clone(), wanted[2].clone()],
            &wanted,
        ),
    ];

    assert_eq!(held, [Ok(()), Ok(())]);
    assert!(found.iter().all(Result::is_err), "{found:?}");
    assert_eq!(
        found[0],
        Err(
            "what is due gave `y` in `b` at 20 before `x` in `a` at 10, which is not the \
             earliest first"
                .to_owned()
        )
    );
    assert_eq!(
        found[1],
        Err(
            "what is due gave 2 items [`x` in `a` at 10, `y` in `b` at 20], where 3 items [`x` \
             in `a` at 10, `y` in `b` at 20, `z` in `a` at 20] were due"
                .to_owned()
        )
    );
}

/// What is found of what is due stays short however many items a store gave.
///
/// Scenario: a store that gave ten thousand items, each due at its own time, where one was due.
///
/// Expected behavior:
/// - it is found;
/// - what is found holds fewer than four hundred characters.
#[test]
fn what_is_found_of_what_is_due_stays_short() {
    let many: Vec<Due> = (0..10_000).map(|n| item("a", "x", n)).collect();

    let said = due("what is due by 10000", &many, &[item("a", "x", 0)]);

    let said = said.unwrap_err();
    assert!(said.len() < 400, "{}", said.len());
}
