// SPDX-License-Identifier: Apache-2.0
//! The judgments of the operator's clauses, over answers built by hand and over what the workload
//! writes.

use kernel::shape::ledger::Id;
use store::{Era, Error, Row};

use super::{Held, heads, held, refused};
use crate::fixture::{EMPTY, at, entries_of, fed_of, head_after, space};

/// Returns what a store holds of space `a` after workload steps 1 to `k`, at the era given, as
/// a right store's reads give it.
fn after_steps(era: u64, k: u64) -> Held {
    let s = space("a");
    let facts = [("size", (k % 4 + 1).to_string()), ("steps", k.to_string())]
        .into_iter()
        .map(|(id, written)| Row {
            id: Id(id.to_owned()),
            written: written.into_bytes(),
        })
        .collect();
    Held {
        era: Era(era),
        spaces: vec![(
            s.clone(),
            head_after(k),
            fed_of(&entries_of(&s, Era(era), 1, k)),
            facts,
            i64::try_from(k).unwrap_or(i64::MAX),
        )],
    }
}

/// Heads are judged by space, in any order of the spaces.
///
/// Scenario: the heads of two spaces held against the same in the other order, against one
/// space alone, and against one at another bookmark.
///
/// Expected behavior:
/// - the other order is held;
/// - one alone and one at another bookmark are each found, and what is found names both lists.
#[test]
fn heads_are_judged_by_space_in_any_order() {
    let due = [(space("a"), at(1, 3)), (space("b"), at(2, 9))];

    let swapped = heads("the backup", &[due[1].clone(), due[0].clone()], &due);
    let alone = heads("the backup", &due[..1], &due);
    let moved = heads(
        "the backup",
        &[due[0].clone(), (space("b"), at(2, 8))],
        &due,
    );

    assert_eq!(swapped, Ok(()));
    assert_eq!(
        alone,
        Err(
            "the backup gave the heads [`a` at (1, 3)], where [`a` at (1, 3), `b` at (2, 9)] were \
             due"
            .to_owned()
        )
    );
    assert!(moved.is_err());
}

/// What a store holds is judged by its era, each space's head, its feed, its facts and its sum.
///
/// Scenario: what a right store holds after five workload steps, held against itself, and
/// against the same at another era, after four steps, with no space, with the facts of
/// another step, and with the sum of its measure at nothing.
///
/// Expected behavior:
/// - the same is held;
/// - each of the others is found;
/// - what is found of the era names both eras;
/// - what is found of the sum names both sums.
#[test]
fn what_a_store_holds_is_judged_by_its_era_head_feed_and_facts() {
    let due = after_steps(3, 5);
    let mut other_facts = due.clone();
    if let Some(space) = other_facts.spaces.get_mut(0) {
        space.3 = after_steps(3, 4).spaces.remove(0).3;
    }
    let mut no_sum = due.clone();
    if let Some(space) = no_sum.spaces.get_mut(0) {
        space.4 = 0;
    }

    let same = held("after the restore", &due, &due);
    let found = [
        held("after the restore", &after_steps(4, 5), &due),
        held("after the restore", &after_steps(3, 4), &due),
        held(
            "after the restore",
            &Held {
                era: Era(3),
                spaces: Vec::new(),
            },
            &due,
        ),
        held("after the restore", &other_facts, &due),
        held("after the restore", &no_sum, &due),
    ];

    assert_eq!(same, Ok(()));
    assert!(found.iter().all(Result::is_err), "{found:?}");
    assert_eq!(
        found[0],
        Err("after the restore, the store's era is 4, where 3 was due".to_owned())
    );
    assert_eq!(
        found[4],
        Err(
            "after the restore, the sum of the workload's measure in `a` is 0, where 5 was due"
                .to_owned()
        )
    );
}

/// A space with no entry is held at the empty head, with no feed and no facts.
///
/// Scenario: what a new place holds of space `a`, held against itself and against the store
/// after one workload step.
///
/// Expected behavior:
/// - itself is held;
/// - the store after one step is found, at its head.
#[test]
fn a_space_with_no_entry_is_held_at_the_empty_head() {
    let empty = Held {
        era: Era(0),
        spaces: vec![(space("a"), EMPTY, Vec::new(), Vec::new(), 0)],
    };

    let same = held("a new place", &empty, &empty);
    let written = held("a new place", &after_steps(0, 1), &empty);

    assert_eq!(same, Ok(()));
    assert_eq!(
        written,
        Err("a new place, the head of `a` is at (1, 2), where (0, 0) was due".to_owned())
    );
}

/// An operator's call is judged refused only by the error due, and what is found says the
/// heads in words.
///
/// Scenario: a restore that answered `stale_era`, `unreadable`, and the heads of one space,
/// each held against `stale_era` being due.
///
/// Expected behavior:
/// - `stale_era` is held;
/// - `unreadable` is found, naming both codes;
/// - the heads are found, said as spaces and bookmarks.
#[test]
fn an_operator_s_call_is_judged_refused_only_by_the_error_due() {
    let stale = refused("the restore", &Err(Error::StaleEra), Error::StaleEra);
    let other = refused("the restore", &Err(Error::Unreadable), Error::StaleEra);
    let landed = refused(
        "the restore",
        &Ok(vec![(space("a"), at(1, 3))]),
        Error::StaleEra,
    );

    assert_eq!(stale, Ok(()));
    assert_eq!(
        other,
        Err("the restore answered `unreadable`, where `stale_era` was due".to_owned())
    );
    assert_eq!(
        landed,
        Err("the restore gave the heads [`a` at (1, 3)], where `stale_era` was due".to_owned())
    );
}
