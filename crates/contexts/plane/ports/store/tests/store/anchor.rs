// SPDX-License-Identifier: Apache-2.0
//! The anchor in memory: what it advances and records reads back whole, a refusal writes
//! nothing, and it can be shared between threads. The rule it applies is `rule.rs`'s.

use std::collections::BTreeMap;

use kernel::shape::ledger::{Generation, Revision};
use munus_store::{Advance, Anchor, Anchored, Era, Error, MemoryAnchor};

use crate::{checkpoint, count, kind, ready, space};

/// Returns the advance to era 3, with space `a` at generation 2, its count of tasks at 7 and its
/// highest revision issued at 9.
fn first() -> Advance {
    Advance {
        era: Some(Era(3)),
        generations: vec![(space("a"), Generation(2))],
        counts: vec![count("a", "task", 7)],
        issued: vec![(space("a"), Revision(9))],
    }
}

/// Returns what an anchor holds after `first` and the record of checkpoint 5.
fn after_first() -> Anchored {
    Anchored {
        era: Era(3),
        generations: BTreeMap::from([(space("a"), Generation(2))]),
        checkpoint: Some(checkpoint(5)),
        counts: BTreeMap::from([(kind("a", "task"), 7)]),
        issued: BTreeMap::from([(space("a"), Revision(9))]),
    }
}

/// A new anchor in memory holds era 0 and nothing else.
///
/// Scenario: an anchor kept in memory, made and never advanced.
///
/// Expected behavior:
/// - its read gives era 0, no generation, no checkpoint, no count and no highest revision issued.
#[test]
fn a_new_anchor_holds_era_zero_and_nothing_else() {
    let anchor = MemoryAnchor::new();

    let held = ready(anchor.read());

    assert_eq!(held, Ok(Anchored::default()));
}

/// What the anchor in memory advances and records it answers, and reads back whole.
///
/// Scenario: a new anchor in memory is advanced to era 3, with space `a` at generation 2, its
/// count of tasks at 7 and its highest revision issued at 9, and then records checkpoint 5.
///
/// Expected behavior:
/// - the advance answers era 3, `a` at 2, `a`'s tasks at 7, its highest revision issued at 9 and
///   no checkpoint;
/// - the record answers the same with checkpoint 5;
/// - a later read gives what the record answered.
#[test]
fn what_the_anchor_in_memory_advances_and_records_reads_back_whole() {
    let anchor = MemoryAnchor::new();

    let advanced = ready(anchor.advance(first()));
    let recorded = ready(anchor.record(checkpoint(5)));

    let mut expected = after_first();
    expected.checkpoint = None;
    assert_eq!(advanced, Ok(expected));
    assert_eq!(recorded, Ok(after_first()));
    assert_eq!(ready(anchor.read()), Ok(after_first()));
}

/// A refused advance, or a refused record, writes nothing.
///
/// Scenario: an anchor in memory at era 3, with space `a` at generation 2, its count of tasks at
/// 7, its highest revision issued at 9 and checkpoint 5, is asked to advance to era 4 and space
/// `b` to generation 1 and space `a` to generation 1; and then to record checkpoint 4.
///
/// Expected behavior:
/// - the advance is refused with `AdvanceBehind`, and the anchor then reads as it held;
/// - the record is refused with `AdvanceBehind`, and the anchor then reads as it held.
#[test]
fn a_refused_advance_or_record_writes_nothing() {
    let anchor = MemoryAnchor::new();
    ready(anchor.advance(first())).unwrap();
    ready(anchor.record(checkpoint(5))).unwrap();
    let behind = Advance {
        era: Some(Era(4)),
        generations: vec![(space("b"), Generation(1)), (space("a"), Generation(1))],
        counts: Vec::new(),
        issued: Vec::new(),
    };

    let advanced = ready(anchor.advance(behind));
    let after_advance = ready(anchor.read());
    let recorded = ready(anchor.record(checkpoint(4)));
    let after_record = ready(anchor.read());

    assert_eq!(
        (advanced, after_advance),
        (Err(Error::AdvanceBehind), Ok(after_first()))
    );
    assert_eq!(
        (recorded, after_record),
        (Err(Error::AdvanceBehind), Ok(after_first()))
    );
}

/// The anchor in memory can be shared between threads.
///
/// Scenario: an anchor in memory, advanced to era 1 from another thread than the one that made
/// it, as a server's tasks would.
///
/// Expected behavior:
/// - the advance made on the other thread answers era 1 and nothing else;
/// - a read on the first thread then gives the same.
#[test]
fn the_anchor_in_memory_can_be_shared_between_threads() {
    let anchor = MemoryAnchor::new();

    let answer = std::thread::scope(|scope| {
        scope
            .spawn(|| {
                ready(anchor.advance(Advance {
                    era: Some(Era(1)),
                    ..Advance::default()
                }))
            })
            .join()
            .unwrap()
    });

    let expected = Anchored {
        era: Era(1),
        ..Anchored::default()
    };
    assert_eq!(answer, Ok(expected.clone()));
    assert_eq!(ready(anchor.read()), Ok(expected));
}
