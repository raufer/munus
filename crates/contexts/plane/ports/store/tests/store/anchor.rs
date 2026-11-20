// SPDX-License-Identifier: Apache-2.0
//! The anchor in memory: what was advanced reads back, nothing goes back, and the last
//! checkpoint is kept (§9, clause 4).

use std::collections::BTreeMap;

use kernel::shape::ledger::{Generation, Name, Space};
use munus_store::{Advance, Anchor, Anchored, Checkpoint, Count, Era, Error, MemoryAnchor};

use crate::ready;

/// Returns the space of the given name.
fn space(name: &str) -> Space {
    Space(Name(name.to_owned()))
}

/// Returns the count of a kind of id in a space, moved to `next`.
fn count(name: &str, kind: &str, next: u64) -> Count {
    Count {
        space: space(name),
        kind: Name(kind.to_owned()),
        next,
    }
}

/// Returns a checkpoint of a number, with bytes that say it.
fn checkpoint(number: u64) -> Checkpoint {
    Checkpoint {
        number,
        signed: format!("signed {number}").into_bytes(),
    }
}

/// Returns an anchor in memory at era 3, with space `a` at generation 2 and its count of tasks
/// at 7.
fn advanced() -> MemoryAnchor {
    let anchor = MemoryAnchor::new();
    let advance = Advance {
        era: Some(Era(3)),
        generations: vec![(space("a"), Generation(2))],
        counts: vec![count("a", "task", 7)],
    };
    ready(anchor.advance(advance)).unwrap();
    anchor
}

/// Makes an advance, and returns its answer and what the anchor holds after it.
fn attempt(anchor: &MemoryAnchor, advance: Advance) -> (Result<Anchored, Error>, Anchored) {
    let answer = ready(anchor.advance(advance));
    (answer, ready(anchor.read()).unwrap())
}

/// A new anchor in memory holds era 0 and nothing else.
///
/// Scenario: an anchor kept in memory, made and never advanced.
///
/// Expected behavior:
/// - its read gives era 0, no generation, no checkpoint and no count.
#[test]
fn a_new_anchor_holds_era_zero_and_nothing_else() {
    let anchor = MemoryAnchor::new();

    let held = ready(anchor.read());

    assert_eq!(held, Ok(Anchored::default()));
}

/// What an advance moves forward reads back, beside what it left alone.
///
/// Scenario: an anchor in memory at era 3, with space `a` at generation 2 and its count of
/// tasks at 7, is advanced to era 4, space `b` at generation 1 and `a`'s count of sets at 1.
///
/// Expected behavior:
/// - the advance answers what the anchor holds after it;
/// - a later read gives the same: era 4, `a` at 2 and `b` at 1, `a`'s tasks at 7 and its sets
///   at 1, and no checkpoint.
#[test]
fn what_an_advance_moves_forward_reads_back_beside_what_it_left_alone() {
    let anchor = advanced();
    let advance = Advance {
        era: Some(Era(4)),
        generations: vec![(space("b"), Generation(1))],
        counts: vec![count("a", "set", 1)],
    };

    let answer = ready(anchor.advance(advance));

    let expected = Anchored {
        era: Era(4),
        generations: BTreeMap::from([(space("a"), Generation(2)), (space("b"), Generation(1))]),
        checkpoint: None,
        counts: BTreeMap::from([
            ((space("a"), Name("set".to_owned())), 1),
            ((space("a"), Name("task".to_owned())), 7),
        ]),
    };
    assert_eq!(answer, Ok(expected.clone()));
    assert_eq!(ready(anchor.read()), Ok(expected));
}

/// An advance that would move the era back, or leave it where it is, is refused.
///
/// Scenario: an anchor in memory at era 3 is asked to advance to era 2, and then to era 3.
///
/// Expected behavior:
/// - each advance is refused with `AdvanceBehind`;
/// - after each, the anchor holds what it held.
#[test]
fn an_advance_that_would_not_move_the_era_forward_is_refused() {
    let anchor = advanced();
    let before = ready(anchor.read()).unwrap();

    for era in [Era(2), Era(3)] {
        let advance = Advance {
            era: Some(era),
            ..Advance::default()
        };

        let (answer, after) = attempt(&anchor, advance);

        assert_eq!(answer, Err(Error::AdvanceBehind));
        assert_eq!(after, before);
    }
}

/// An advance that would move a space's generation back, or leave it where it is, is refused.
///
/// Scenario: an anchor in memory holds space `a` at generation 2, and is asked to advance `a` to
/// generation 1, then to generation 2; and space `c`, which it does not hold, to generation 0.
///
/// Expected behavior:
/// - each advance is refused with `AdvanceBehind`;
/// - after each, the anchor holds what it held.
#[test]
fn an_advance_that_would_not_move_a_generation_forward_is_refused() {
    let anchor = advanced();
    let before = ready(anchor.read()).unwrap();

    for (name, generation) in [("a", 1), ("a", 2), ("c", 0)] {
        let advance = Advance {
            generations: vec![(space(name), Generation(generation))],
            ..Advance::default()
        };

        let (answer, after) = attempt(&anchor, advance);

        assert_eq!(answer, Err(Error::AdvanceBehind));
        assert_eq!(after, before);
    }
}

/// An advance that would move a count of made ids back, or leave it where it is, is refused.
///
/// Scenario: an anchor in memory holds space `a`'s count of tasks at 7, and is asked to advance
/// it to 6, then to 7, as a second writer that read 7 would; and `a`'s count of sets, which it
/// does not hold, to 0 (§9, clause 3).
///
/// Expected behavior:
/// - each advance is refused with `AdvanceBehind`;
/// - after each, the anchor holds what it held.
#[test]
fn an_advance_that_would_not_move_a_count_forward_is_refused() {
    let anchor = advanced();
    let before = ready(anchor.read()).unwrap();

    for (kind, next) in [("task", 6), ("task", 7), ("set", 0)] {
        let advance = Advance {
            counts: vec![count("a", kind, next)],
            ..Advance::default()
        };

        let (answer, after) = attempt(&anchor, advance);

        assert_eq!(answer, Err(Error::AdvanceBehind));
        assert_eq!(after, before);
    }
}

/// An advance with one value behind writes none of the others.
///
/// Scenario: an anchor in memory at era 3, with space `a` at generation 2, is asked to advance to
/// era 4 and space `b` to generation 1, and space `a` to generation 1.
///
/// Expected behavior:
/// - the advance is refused with `AdvanceBehind`;
/// - the anchor still holds era 3 and space `a` at generation 2, and no space `b`.
#[test]
fn an_advance_with_one_value_behind_writes_none_of_the_others() {
    let anchor = advanced();
    let advance = Advance {
        era: Some(Era(4)),
        generations: vec![(space("b"), Generation(1)), (space("a"), Generation(1))],
        counts: Vec::new(),
    };

    let (answer, after) = attempt(&anchor, advance);

    assert_eq!(answer, Err(Error::AdvanceBehind));
    assert_eq!(
        (after.era, after.generations),
        (Era(3), BTreeMap::from([(space("a"), Generation(2))]))
    );
}

/// A checkpoint is recorded in place of the last, and the advanced values stay.
///
/// Scenario: an anchor in memory at era 3 records checkpoint 1, then checkpoint 2.
///
/// Expected behavior:
/// - the second record answers what the anchor holds: checkpoint 2, with era 3 kept;
/// - a later read gives checkpoint 2.
#[test]
fn a_checkpoint_is_recorded_in_place_of_the_last() {
    let anchor = advanced();
    ready(anchor.record(checkpoint(1))).unwrap();

    let answer = ready(anchor.record(checkpoint(2))).unwrap();

    assert_eq!(
        (answer.era, answer.checkpoint),
        (Era(3), Some(checkpoint(2)))
    );
    assert_eq!(
        ready(anchor.read()).unwrap().checkpoint,
        Some(checkpoint(2))
    );
}

/// A checkpoint whose number is not after the last one's is refused, and the newest is kept.
///
/// Scenario: an anchor in memory holds checkpoint 5, and is asked to record checkpoint 4, then
/// another checkpoint 5 with other bytes.
///
/// Expected behavior:
/// - each record is refused with `AdvanceBehind`;
/// - after each, the anchor still holds the first checkpoint 5.
#[test]
fn a_checkpoint_not_after_the_last_is_refused_and_the_newest_kept() {
    let anchor = MemoryAnchor::new();
    ready(anchor.record(checkpoint(5))).unwrap();
    let other = Checkpoint {
        number: 5,
        signed: b"other".to_vec(),
    };

    for older in [checkpoint(4), other] {
        let answer = ready(anchor.record(older));

        assert_eq!(answer, Err(Error::AdvanceBehind));
        assert_eq!(
            ready(anchor.read()).unwrap().checkpoint,
            Some(checkpoint(5))
        );
    }
}

/// The anchor in memory can be shared between threads.
///
/// Scenario: an anchor in memory, advanced from another thread than the one that made it, as a
/// server's tasks would.
///
/// Expected behavior:
/// - the advance made on the other thread answers era 1;
/// - a read on the first thread then gives era 1.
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

    assert_eq!(answer.map(|held| held.era), Ok(Era(1)));
    assert_eq!(ready(anchor.read()).map(|held| held.era), Ok(Era(1)));
}
