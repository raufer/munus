// SPDX-License-Identifier: Apache-2.0
//! The fixture against the judgments: what the workloads write is what the judgments hold of a
//! right store, so that the two cannot drift apart.

use kernel::shape::ledger::Id;
use store::{Era, Read, Row};

use super::{EMPTY, WIDE, at, head_after, ids, next, space, wide, workload};
use crate::judge::{chained, entry_seen_whole, one_revision, step_whole};

/// How many steps of each workload the tests write.
const STEPS: u64 = 20;

/// Returns a read at a head, of the facts or entries given, as a right store gives it.
fn read_of(head: kernel::shape::ledger::Bookmark, rows: Vec<(Id, Vec<u8>)>) -> Read {
    Read {
        era: Era(0),
        head,
        rows: rows
            .into_iter()
            .map(|(id, written)| Row { id, written })
            .collect(),
    }
}

/// The chain the workload writes walks whole under the judgment of a chain.
///
/// Scenario: the entries of the workload's first twenty steps, in their order, each read back
/// as the workload wrote it, as a right store gives them.
///
/// Expected behavior:
/// - the judgment of a chain holds them.
#[test]
fn the_chain_the_workload_writes_walks_whole() {
    let s = space("a");
    let committed: Vec<_> = (1..=STEPS)
        .flat_map(|k| workload(&s, Era(0), k).entries)
        .collect();
    let read: Vec<Vec<u8>> = committed
        .iter()
        .map(|entry| entry.written.clone())
        .collect();

    let walked = chained(&committed, &read);

    assert_eq!(walked, Ok(()));
}

/// Each workload step lands at the revisions after the one before and ends at its head.
///
/// Scenario: the workload's first twenty steps, each with the head it expects and the bookmark
/// of each of its entries, in their order.
///
/// Expected behavior:
/// - each step expects the head after the step before it, the empty head for the first;
/// - its entries take the revisions after that head, one by one, the first at generation 1;
/// - its last entry is at the head after it, and the ids of its entries are its own.
#[test]
fn each_workload_step_lands_after_the_one_before_and_ends_at_its_head() {
    let s = space("a");

    for k in 1..=STEPS {
        let step = workload(&s, Era(0), k);
        let places: Vec<_> = step.entries.iter().map(|entry| entry.at).collect();
        let names: Vec<_> = step
            .entries
            .iter()
            .map(|entry| entry.id.0.clone())
            .collect();
        let mut due = Vec::new();
        let mut place = head_after(k - 1);
        for _ in &step.entries {
            place = next(place);
            due.push(place);
        }

        assert_eq!(
            step.expected,
            if k == 1 { EMPTY } else { head_after(k - 1) },
            "step {k}"
        );
        assert_eq!(places, due, "step {k}");
        assert_eq!(
            (places.last().copied(), names),
            (Some(head_after(k)), ids(k)),
            "step {k}"
        );
    }
}

/// What the workload writes of its facts is a whole step to the judgment of a whole step, and its
/// first entries are seen whole.
///
/// Scenario: for each of the workload's first twenty steps, its two facts read by party at the
/// head after it, and its first entry read by its id at that head and at the head before it,
/// as a right store gives them; and no fact at the empty head.
///
/// Expected behavior:
/// - each read of the facts is the step, and the read at the empty head is step 0;
/// - the first entry, found at the head after its step and not found at the head before it, is
///   seen whole each time.
#[test]
fn the_workload_s_facts_and_first_entries_are_seen_whole() {
    let s = space("a");

    let none = step_whole(&read_of(EMPTY, Vec::new()));

    assert_eq!(none, Ok(0));
    for k in 1..=STEPS {
        let step = workload(&s, Era(0), k);
        let facts = step
            .facts
            .iter()
            .map(|fact| (fact.id.clone(), fact.written.clone()));
        let first = step
            .entries
            .first()
            .map(|entry| (entry.id.clone(), entry.written.clone()));

        let whole = step_whole(&read_of(head_after(k), facts.collect()));
        let seen = entry_seen_whole(&read_of(head_after(k), first.into_iter().collect()), k);
        let unseen = entry_seen_whole(&read_of(head_after(k - 1), Vec::new()), k);

        assert_eq!(whole, Ok(k), "step {k}");
        assert_eq!((seen, unseen), (Ok(()), Ok(())), "step {k}");
    }
}

/// What the wide workload writes is one revision to the judgment of one read.
///
/// Scenario: for each of the wide workload's first twenty steps, its facts read by party at the
/// head of its revision, as a right store gives them.
///
/// Expected behavior:
/// - each read is the step's number, with every one of its facts.
#[test]
fn the_wide_workload_is_read_at_one_revision() {
    let s = space("a");

    for k in 1..=STEPS {
        let step = wide(&s, Era(0), k);
        let facts = step
            .facts
            .iter()
            .map(|fact| (fact.id.clone(), fact.written.clone()));

        let read = one_revision(&read_of(at(1, k), facts.collect()), WIDE);

        assert_eq!(
            (step.expected, read),
            (if k == 1 { EMPTY } else { at(1, k - 1) }, Ok(k))
        );
    }
}
