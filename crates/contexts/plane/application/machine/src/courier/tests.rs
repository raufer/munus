// SPDX-License-Identifier: Apache-2.0
//! The order the loop holds each item of the due list to: of due time, then space, then the
//! fact's id, each by its bytes, an item after the one read before it.

use kernel::shape::ledger::{Id, Name, Space, Time};
use store::Due;

use super::onward;

/// Returns the item of the due list naming `about` of `space`, due at `at`.
fn item(at: u64, space: &str, about: &str) -> Due {
    Due {
        space: Space(Name(space.to_owned())),
        about: Id(about.to_owned()),
        at: Time(at),
    }
}

/// An item is after another by its due time first, then its space, then its fact's id.
///
/// Scenario: the item `b` of the space `play` due at 20, beside items due later, of a later space
/// at that time, and of a later id in that space at that time, each with every other part before
/// its own.
///
/// Expected behavior:
/// - each is after it: a later due time over an earlier space and id, a later space over an
///   earlier id, a later id alone.
#[test]
fn an_item_is_after_another_by_its_due_time_then_its_space_then_its_id() {
    let last = item(20, "play", "b");

    let later = [
        item(21, "a", "a"),
        item(20, "work", "a"),
        item(20, "play", "c"),
    ];

    assert_eq!(later.map(|one| onward(&last, &one)), [true, true, true]);
}

/// The item read before, and any item before it in the order, is never after it.
///
/// Scenario: the item `b` of the space `play` due at 20, beside itself, an item due earlier of a
/// later space and id, one of an earlier space at that time with a later id, and one of an
/// earlier id in that space at that time.
///
/// Expected behavior:
/// - none is after it, so a store that gives the list again from where it began, or the item it
///   was read after, ends the loop's call as a fault, never reads it again without end.
#[test]
fn the_item_read_before_and_any_before_it_is_never_after_it() {
    let last = item(20, "play", "b");

    let not_after = [
        item(20, "play", "b"),
        item(19, "work", "z"),
        item(20, "a", "z"),
        item(20, "play", "a"),
    ];

    assert_eq!(
        not_after.map(|one| onward(&last, &one)),
        [false, false, false, false]
    );
}

/// The order of spaces and of ids is of their bytes, so an upper-case name comes before a
/// lower-case one, as the stores' order does.
///
/// Scenario: the item `b` of the space `play` due at 20, beside the space `Work` and the id `Z`
/// at that time, each before it by its bytes though after it by its letter.
///
/// Expected behavior:
/// - neither is after it.
#[test]
fn spaces_and_ids_are_ordered_by_their_bytes() {
    let last = item(20, "play", "b");

    let by_bytes = [item(20, "Work", "a"), item(20, "play", "Z")];

    assert_eq!(by_bytes.map(|one| onward(&last, &one)), [false, false]);
}
