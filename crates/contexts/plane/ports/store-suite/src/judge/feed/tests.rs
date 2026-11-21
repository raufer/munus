// SPDX-License-Identifier: Apache-2.0
//! The judgments of the feed, over answers built by hand and over what the workload writes.

use store::{Era, Fed, Feed};

use super::{ended, fed, page, too_old};
use crate::fixture::{EMPTY, at, entries_of, fed_of, space};

/// Returns an entry of the feed at a revision of generation 1, written and kept as its number.
fn one(revision: u64) -> Fed {
    let said = revision.to_string().into_bytes();
    Fed {
        at: at(1, revision),
        written: said.clone(),
        content: said,
    }
}

/// A page is judged entries after its cursor, in order, at most its limit.
///
/// Scenario: pages after the cursor at revision 2, with a limit of three: the entries at 3 and 4;
/// none; the entries at 3, 4, 5 and 6; the entry at 2; the entries at 4 and 3; and the answer that
/// the cursor is too old.
///
/// Expected behavior:
/// - the first two are held and give their entries;
/// - each of the others is found;
/// - what is found of an entry out of order names it, and the cursor.
#[test]
fn a_page_is_judged_entries_after_its_cursor_in_order_at_most_its_limit() {
    let after = at(1, 2);

    let held = [
        page("the feed", Feed::Entries(vec![one(3), one(4)]), after, 3),
        page("the feed", Feed::Entries(Vec::new()), after, 3),
    ];
    let found = [
        page(
            "the feed",
            Feed::Entries(vec![one(3), one(4), one(5), one(6)]),
            after,
            3,
        ),
        page("the feed", Feed::Entries(vec![one(2)]), after, 3),
        page("the feed", Feed::Entries(vec![one(4), one(3)]), after, 3),
        page("the feed", Feed::TooOld, after, 3),
    ];

    assert_eq!(held, [Ok(vec![one(3), one(4)]), Ok(Vec::new())]);
    assert!(found.iter().all(Result::is_err), "{found:?}");
    assert_eq!(
        found[2],
        Err(
            "the feed after (1, 2) gave the entry at (1, 3), written 1 bytes `3` with content 1 \
             bytes `3` after the entry at (1, 4), which is not in revision order after the cursor"
                .to_owned()
        )
    );
}

/// A whole feed is judged entry by entry and byte for byte against what was committed.
///
/// Scenario: what the workload's first twenty steps commit, fed back as a right store gives
/// them; then the same with one entry missing, one more, one at another bookmark, one with its
/// content dropped, and two in the other order.
///
/// Expected behavior:
/// - the feed a right store gives is held;
/// - each of the others is found;
/// - what is found of the dropped content names the entry and both contents.
#[test]
fn a_whole_feed_is_judged_entry_by_entry_and_byte_for_byte() {
    let due = fed_of(&entries_of(&space("a"), Era(0), 1, 20));
    let mut missing = due.clone();
    missing.remove(5);
    let mut more = due.clone();
    more.push(one(99));
    let mut moved = due.clone();
    if let Some(fed) = moved.get_mut(3) {
        fed.at = at(1, 70);
    }
    let mut dropped = due.clone();
    if let Some(fed) = dropped.get_mut(0) {
        fed.content.clear();
    }
    let mut swapped = due.clone();
    swapped.swap(1, 2);

    let held = fed("the feed", &due, &due);
    let found = [
        fed("the feed", &missing, &due),
        fed("the feed", &more, &due),
        fed("the feed", &moved, &due),
        fed("the feed", &dropped, &due),
        fed("the feed", &swapped, &due),
    ];

    assert_eq!(held, Ok(()));
    assert!(found.iter().all(Result::is_err), "{found:?}");
    assert_eq!(
        found[3],
        Err(format!(
            "the feed gave {0} entries, where {0} were due; entry 0 is the entry at (1, 1), \
             written 21 bytes `entry s1e0 after none` with content 0 bytes ``, where the entry \
             at (1, 1), written 21 bytes `entry s1e0 after none` with content 19 bytes `the \
             content of s1e0` was due",
            due.len()
        ))
    );
}

/// A cursor is judged too old only by the answer that says so, and an empty page only at the
/// head.
///
/// Scenario: the answer that a cursor is too old, and a page of one entry, each judged as too
/// old; and a feed that gave nothing after the head, and after a cursor short of the head.
///
/// Expected behavior:
/// - the answer that says so is held, and the page is found;
/// - nothing after the head is held, and nothing short of it is found.
#[test]
fn a_cursor_is_judged_too_old_only_by_the_answer_that_says_so() {
    let cursor = at(1, 9);

    let old = too_old("the feed", &Feed::TooOld, cursor);
    let not = too_old("the feed", &Feed::Entries(vec![one(10)]), cursor);
    let at_head = ended("the feed", at(1, 4), at(1, 4));
    let short = ended("the feed", EMPTY, at(1, 4));

    assert_eq!(old, Ok(()));
    assert!(not.is_err());
    assert_eq!(at_head, Ok(()));
    assert_eq!(
        short,
        Err(
            "the feed gave no entry after (0, 0), where the head is at (1, 4) and at least one \
             was due"
                .to_owned()
        )
    );
}
