// SPDX-License-Identifier: Apache-2.0
//! The words of the judgments: a step says its entries' authors, and a list says its first few
//! items and how many more.

use kernel::shape::ledger::Id;
use kernel::shape::parties::{Author, Capacity, Plane};
use store::Era;

use super::{about, few};
use crate::fixture::{EMPTY, at, at_seat, author, entry, in_capacity, owner, space, step};

/// Returns a step of one entry `x`, by the author given.
fn by(who: &Author) -> String {
    let made = vec![entry(at(1, 1), 1, who, "x", b"x")];
    about(&step(&space("a"), Era(0), EMPTY, made, Vec::new()))
}

/// A step's words name each entry's author, so that two steps that differ in the author alone
/// read apart.
///
/// Scenario: five steps of one entry under the id `x`, the same but for its author: a principal
/// at its own agent's seat; the same principal and seat in the capacity of another seat and
/// under a chain of holds, which is the same author of an id; the same principal at another
/// seat; the same principal as the scope's owner; and the plane.
///
/// Expected behavior:
/// - each step's words are given whole, its entry with its author;
/// - the five read apart.
#[test]
fn a_step_s_words_name_each_entry_s_author() {
    let words = [
        by(&author("p")),
        by(&in_capacity("p")),
        by(&at_seat("p", "elsewhere")),
        by(&owner("p")),
        by(&Author::Plane(Plane)),
    ];

    let start = "the step in `a` of era 0 on the head at (0, 0), with the entries [`x` by ";
    assert_eq!(
        words,
        [
            format!("{start}`p` at `a/agent/p`]"),
            format!(
                "{start}`p` at `a/agent/p` in the capacity of `a/agent/held` under holds of the \
                 generations [3]]"
            ),
            format!("{start}`p` at `a/agent/elsewhere`]"),
            format!("{start}`p` as the scope's owner]"),
            format!("{start}the plane]"),
        ]
    );
    let mut apart = words.to_vec();
    apart.dedup();
    assert_eq!(apart.len(), 5);
}

/// A step's words name a capacity that is a hold by the hold's id.
///
/// Scenario: a step of one entry under the id `x`, by the principal `p` at its own agent's seat,
/// in the capacity of the hold `hold-5` (§2).
///
/// Expected behavior:
/// - its words name `p` at `a/agent/p` in the capacity of the hold `hold-5`.
#[test]
fn a_step_s_words_name_a_capacity_that_is_a_hold_by_its_id() {
    let mut held = author("p");
    if let Author::Principal { capacity, .. } = &mut held {
        *capacity = Some(Capacity::Hold(Id("hold-5".to_owned())));
    }

    let words = by(&held);

    assert_eq!(
        words,
        "the step in `a` of era 0 on the head at (0, 0), with the entries [`x` by `p` at \
         `a/agent/p` in the capacity of the hold `hold-5`]"
    );
}

/// A list says its first eight items and how many more, however long it is.
///
/// Scenario: lists of three items, of eight, and of twenty.
///
/// Expected behavior:
/// - three and eight are given whole;
/// - twenty gives its first eight, and says twelve more.
#[test]
fn a_list_says_its_first_eight_items_and_how_many_more() {
    let items = |count: usize| -> Vec<String> { (0..count).map(|n| n.to_string()).collect() };

    let said = [few(&items(3)), few(&items(8)), few(&items(20))];

    assert_eq!(
        said,
        [
            "0, 1, 2".to_owned(),
            "0, 1, 2, 3, 4, 5, 6, 7".to_owned(),
            "0, 1, 2, 3, 4, 5, 6, 7, and 12 more".to_owned(),
        ]
    );
}
