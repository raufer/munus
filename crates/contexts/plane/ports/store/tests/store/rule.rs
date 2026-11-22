// SPDX-License-Identifier: Apache-2.0
//! The anchor's rule, which every anchor applies before it writes: what it holds after an
//! advance or a record, or the refusal (§9, clause 4). Nothing in it goes back.

use std::collections::BTreeMap;

use kernel::shape::ledger::{Generation, Revision};
use munus_store::{Advance, Anchored, Checkpoint, Era, Error};

use crate::{checkpoint, count, kind, space};

/// Returns what an anchor holds at era 3, with space `a` at generation 2, its count of tasks at
/// 7, its highest revision issued at 9, and checkpoint 5.
fn held() -> Anchored {
    Anchored {
        era: Era(3),
        generations: BTreeMap::from([(space("a"), Generation(2))]),
        checkpoint: Some(checkpoint(5)),
        counts: BTreeMap::from([(kind("a", "task"), 7)]),
        issued: BTreeMap::from([(space("a"), Revision(9))]),
    }
}

/// What an advance moves forward stands beside what it left alone.
///
/// Scenario: an anchor at era 3, with space `a` at generation 2, its count of tasks at 7, its
/// highest revision issued at 9 and checkpoint 5, is advanced to era 4, space `b` at generation 1
/// and `a`'s count of sets at 1.
///
/// Expected behavior:
/// - what it holds after is era 4, `a` at 2 and `b` at 1, checkpoint 5, `a`'s tasks at 7 and its
///   sets at 1, and `a`'s highest revision issued at 9.
#[test]
fn what_an_advance_moves_forward_stands_beside_what_it_left_alone() {
    let advance = Advance {
        era: Some(Era(4)),
        generations: vec![(space("b"), Generation(1))],
        counts: vec![count("a", "set", 1)],
        issued: Vec::new(),
    };

    let after = held().advanced(&advance);

    let expected = Anchored {
        era: Era(4),
        generations: BTreeMap::from([(space("a"), Generation(2)), (space("b"), Generation(1))]),
        checkpoint: Some(checkpoint(5)),
        counts: BTreeMap::from([(kind("a", "set"), 1), (kind("a", "task"), 7)]),
        issued: BTreeMap::from([(space("a"), Revision(9))]),
    };
    assert_eq!(after, Ok(expected));
}

/// An advance that would move the era back, or leave it where it is, is refused.
///
/// Scenario: an anchor at era 3 is advanced to era 2, and, apart, to era 3.
///
/// Expected behavior:
/// - both advances are refused with `AdvanceBehind`.
#[test]
fn an_advance_that_would_not_move_the_era_forward_is_refused() {
    let to = |era| Advance {
        era: Some(Era(era)),
        ..Advance::default()
    };

    let answers = [held().advanced(&to(2)), held().advanced(&to(3))];

    assert_eq!(
        answers,
        [Err(Error::AdvanceBehind), Err(Error::AdvanceBehind)]
    );
}

/// An advance that would move a space's generation back, or leave it where it is, is refused.
///
/// Scenario: an anchor holds space `a` at generation 2 and no space `c`; it is advanced, each
/// time apart, `a` to generation 1, `a` to generation 2, and `c` to generation 0, at which a
/// space it does not hold stands.
///
/// Expected behavior:
/// - the three advances are refused with `AdvanceBehind`.
#[test]
fn an_advance_that_would_not_move_a_generation_forward_is_refused() {
    let to = |name, generation| Advance {
        generations: vec![(space(name), Generation(generation))],
        ..Advance::default()
    };

    let answers = [
        held().advanced(&to("a", 1)),
        held().advanced(&to("a", 2)),
        held().advanced(&to("c", 0)),
    ];

    assert_eq!(answers, [const { Err(Error::AdvanceBehind) }; 3]);
}

/// An advance that would move a count of made ids back, or leave it where it is, is refused.
///
/// Scenario: an anchor holds space `a`'s count of tasks at 7 and no count of sets; it is
/// advanced, each time apart, the tasks to 6, the tasks to 7, as a second writer that read 7
/// would, and the sets to 0, at which a count it does not hold stands (§9, clause 3).
///
/// Expected behavior:
/// - the three advances are refused with `AdvanceBehind`.
#[test]
fn an_advance_that_would_not_move_a_count_forward_is_refused() {
    let to = |of, next| Advance {
        counts: vec![count("a", of, next)],
        ..Advance::default()
    };

    let answers = [
        held().advanced(&to("task", 6)),
        held().advanced(&to("task", 7)),
        held().advanced(&to("set", 0)),
    ];

    assert_eq!(answers, [const { Err(Error::AdvanceBehind) }; 3]);
}

/// An advance with one value behind is refused whole.
///
/// Scenario: an anchor at era 3, with space `a` at generation 2, is advanced to era 4, space `b`
/// to generation 1, and space `a` to generation 1.
///
/// Expected behavior:
/// - the advance is refused with `AdvanceBehind`, though its era and `b` move forward.
#[test]
fn an_advance_with_one_value_behind_is_refused_whole() {
    let advance = Advance {
        era: Some(Era(4)),
        generations: vec![(space("b"), Generation(1)), (space("a"), Generation(1))],
        counts: Vec::new(),
        issued: Vec::new(),
    };

    let after = held().advanced(&advance);

    assert_eq!(after, Err(Error::AdvanceBehind));
}

/// An advance that names nothing changes nothing.
///
/// Scenario: an anchor at era 3, with space `a` at generation 2, its count of tasks at 7, its
/// highest revision issued at 9 and checkpoint 5, is given an advance that names no era, no
/// generation, no count and no highest revision issued.
///
/// Expected behavior:
/// - what it holds after is what it held.
#[test]
fn an_advance_that_names_nothing_changes_nothing() {
    let after = held().advanced(&Advance::default());

    assert_eq!(after, Ok(held()));
}

/// A space named twice in one advance is taken in order: at one value it is refused, ascending
/// the last stands.
///
/// Scenario: an anchor holds space `a` at generation 2; one advance names `a` at 3 twice, and
/// another, apart, names `a` at 3 and then at 4.
///
/// Expected behavior:
/// - the first advance is refused with `AdvanceBehind`;
/// - after the second, `a` stands at 4 and the rest is as held.
#[test]
fn a_space_named_twice_in_one_advance_is_taken_in_order() {
    let twice = |first, second| Advance {
        generations: vec![
            (space("a"), Generation(first)),
            (space("a"), Generation(second)),
        ],
        ..Advance::default()
    };

    let answers = [held().advanced(&twice(3, 3)), held().advanced(&twice(3, 4))];

    let mut expected = held();
    expected.generations.insert(space("a"), Generation(4));
    assert_eq!(answers, [Err(Error::AdvanceBehind), Ok(expected)]);
}

/// A count named twice in one advance is taken in order: at one value it is refused, ascending
/// the last stands.
///
/// Scenario: an anchor holds space `a`'s count of tasks at 7; one advance names it at 8 twice,
/// as two ids made from one read would, and another, apart, names it at 8 and then at 9.
///
/// Expected behavior:
/// - the first advance is refused with `AdvanceBehind`;
/// - after the second, the count stands at 9 and the rest is as held.
#[test]
fn a_count_named_twice_in_one_advance_is_taken_in_order() {
    let twice = |first, second| Advance {
        counts: vec![count("a", "task", first), count("a", "task", second)],
        ..Advance::default()
    };

    let answers = [held().advanced(&twice(8, 8)), held().advanced(&twice(8, 9))];

    let mut expected = held();
    expected.counts.insert(kind("a", "task"), 9);
    assert_eq!(answers, [Err(Error::AdvanceBehind), Ok(expected)]);
}

/// A highest revision issued that an advance moves forward stands beside what it left alone.
///
/// Scenario: an anchor at era 3, with space `a` at generation 2, its count of tasks at 7, its
/// highest revision issued at 9 and checkpoint 5, is advanced, as the plane reserves a block
/// ahead before a step lands past what it holds (§1.1), to `a`'s highest revision issued at 1033
/// and `b`'s, which it does not hold, at 4.
///
/// Expected behavior:
/// - what it holds after is `a`'s highest revision issued at 1033 and `b`'s at 4, with era 3, `a`
///   at generation 2, `a`'s tasks at 7 and checkpoint 5.
#[test]
fn a_highest_revision_issued_moved_forward_stands_beside_what_the_advance_left_alone() {
    let advance = Advance {
        issued: vec![(space("a"), Revision(1033)), (space("b"), Revision(4))],
        ..Advance::default()
    };

    let after = held().advanced(&advance);

    let expected = Anchored {
        issued: BTreeMap::from([(space("a"), Revision(1033)), (space("b"), Revision(4))]),
        ..held()
    };
    assert_eq!(after, Ok(expected));
}

/// An advance that would move a space's highest revision issued back, or leave it where it is, is
/// refused.
///
/// Scenario: an anchor holds space `a`'s highest revision issued at 9 and none for `c`; it is
/// advanced, each time apart, `a` to 8, `a` to 9, as a second writer that read 9 would, and `c`
/// to 0, at which a space it holds none for stands (§1.1).
///
/// Expected behavior:
/// - the three advances are refused with `AdvanceBehind`.
#[test]
fn an_advance_that_would_not_move_a_highest_revision_issued_forward_is_refused() {
    let to = |name, revision| Advance {
        issued: vec![(space(name), Revision(revision))],
        ..Advance::default()
    };

    let answers = [
        held().advanced(&to("a", 8)),
        held().advanced(&to("a", 9)),
        held().advanced(&to("c", 0)),
    ];

    assert_eq!(answers, [const { Err(Error::AdvanceBehind) }; 3]);
}

/// An advance whose highest revision issued is behind is refused whole, the values before it
/// moving forward included.
///
/// Scenario: an anchor at era 3, with space `a` at generation 2, its count of tasks at 7 and its
/// highest revision issued at 9, is advanced to era 4, `a` at generation 3, `a`'s tasks at 8, and
/// the highest revision issued of `b` to 4 and of `a` to 8.
///
/// Expected behavior:
/// - the advance is refused with `AdvanceBehind`, though every other value it names moves forward.
#[test]
fn an_advance_whose_highest_revision_issued_is_behind_is_refused_whole() {
    let advance = Advance {
        era: Some(Era(4)),
        generations: vec![(space("a"), Generation(3))],
        counts: vec![count("a", "task", 8)],
        issued: vec![(space("b"), Revision(4)), (space("a"), Revision(8))],
    };

    let after = held().advanced(&advance);

    assert_eq!(after, Err(Error::AdvanceBehind));
}

/// A highest revision issued named twice in one advance is taken in order: at one value it is
/// refused, ascending the last stands.
///
/// Scenario: an anchor holds space `a`'s highest revision issued at 9; one advance names it at 10
/// twice, and another, apart, names it at 10 and then at 11.
///
/// Expected behavior:
/// - the first advance is refused with `AdvanceBehind`;
/// - after the second, `a`'s highest revision issued stands at 11 and the rest is as held.
#[test]
fn a_highest_revision_issued_named_twice_in_one_advance_is_taken_in_order() {
    let twice = |first, second| Advance {
        issued: vec![
            (space("a"), Revision(first)),
            (space("a"), Revision(second)),
        ],
        ..Advance::default()
    };

    let answers = [
        held().advanced(&twice(10, 10)),
        held().advanced(&twice(10, 11)),
    ];

    let mut expected = held();
    expected.issued.insert(space("a"), Revision(11));
    assert_eq!(answers, [Err(Error::AdvanceBehind), Ok(expected)]);
}

/// A checkpoint is recorded in place of the last, and everything else held stays.
///
/// Scenario: an anchor at era 3, with space `a` at generation 2, its count of tasks at 7, its
/// highest revision issued at 9 and checkpoint 5, records checkpoint 6.
///
/// Expected behavior:
/// - what it holds after is checkpoint 6, with era 3, `a` at 2, `a`'s tasks at 7 and its highest
///   revision issued at 9.
#[test]
fn a_checkpoint_is_recorded_in_place_of_the_last_and_everything_else_stays() {
    let after = held().recorded(checkpoint(6));

    let mut expected = held();
    expected.checkpoint = Some(checkpoint(6));
    assert_eq!(after, Ok(expected));
}

/// A checkpoint whose number is not after the last one's is refused.
///
/// Scenario: an anchor holds checkpoint 5, and records, each time apart, checkpoint 4 and
/// another checkpoint 5 with other bytes.
///
/// Expected behavior:
/// - both records are refused with `AdvanceBehind`.
#[test]
fn a_checkpoint_not_after_the_last_is_refused() {
    let other = Checkpoint {
        number: 5,
        signed: b"other".to_vec(),
    };

    let answers = [held().recorded(checkpoint(4)), held().recorded(other)];

    assert_eq!(
        answers,
        [Err(Error::AdvanceBehind), Err(Error::AdvanceBehind)]
    );
}

/// The first checkpoint may be numbered 0.
///
/// Scenario: an anchor that holds nothing records checkpoint 0.
///
/// Expected behavior:
/// - what it holds after is checkpoint 0, and nothing else.
#[test]
fn the_first_checkpoint_may_be_numbered_zero() {
    let after = Anchored::default().recorded(checkpoint(0));

    let expected = Anchored {
        checkpoint: Some(checkpoint(0)),
        ..Anchored::default()
    };
    assert_eq!(after, Ok(expected));
}

/// The least number an anchor holds no value at: 2^63, past what a store's integer holds.
const PAST: u64 = 1 << 63;

/// An advance that names a value not below 2^63, of any kind, is refused as too large.
///
/// Scenario: an anchor at era 3, with space `a` at generation 2, its count of tasks at 7 and its
/// highest revision issued at 9, is advanced, each time apart, to an era of 2^63, `a`'s generation
/// at 2^63, `a`'s count of tasks at 2^63, `a`'s highest revision issued at 2^63, and `a`'s count of
/// sets at the greatest number of 64 bits; and to era 2^63 − 1.
///
/// Expected behavior:
/// - the five advances past the bound are refused with `TooLarge`;
/// - the advance to era 2^63 − 1 moves the era there, and nothing else.
#[test]
fn an_advance_that_names_a_value_not_below_2_63_is_refused_as_too_large() {
    let past = [
        Advance {
            era: Some(Era(PAST)),
            ..Advance::default()
        },
        Advance {
            generations: vec![(space("a"), Generation(PAST))],
            ..Advance::default()
        },
        Advance {
            counts: vec![count("a", "task", PAST)],
            ..Advance::default()
        },
        Advance {
            issued: vec![(space("a"), Revision(PAST))],
            ..Advance::default()
        },
        Advance {
            counts: vec![count("a", "set", u64::MAX)],
            ..Advance::default()
        },
    ];
    let last = Advance {
        era: Some(Era(PAST - 1)),
        ..Advance::default()
    };

    let answers = past.map(|advance| held().advanced(&advance));
    let at_the_last = held().advanced(&last);

    assert_eq!(answers, [const { Err(Error::TooLarge) }; 5]);
    let expected = Anchored {
        era: Era(PAST - 1),
        ..held()
    };
    assert_eq!(at_the_last, Ok(expected));
}

/// A value past the bound is refused as too large before a value behind is refused as behind.
///
/// Scenario: an anchor at era 3, with space `a` at generation 2, is advanced to era 2, which is
/// behind, and then, in the same advance, `a`'s highest revision issued to 2^63.
///
/// Expected behavior:
/// - the advance is refused with `TooLarge`, not `AdvanceBehind`.
#[test]
fn a_value_past_the_bound_is_refused_before_a_value_behind() {
    let advance = Advance {
        era: Some(Era(2)),
        issued: vec![(space("a"), Revision(PAST))],
        ..Advance::default()
    };

    let after = held().advanced(&advance);

    assert_eq!(after, Err(Error::TooLarge));
}

/// A checkpoint numbered not below 2^63 is refused as too large, the first one among them.
///
/// Scenario: an anchor that holds checkpoint 5, and one that holds none, each record a checkpoint
/// numbered 2^63; the one that holds none then records one numbered 2^63 − 1.
///
/// Expected behavior:
/// - both records at 2^63 are refused with `TooLarge`;
/// - the record at 2^63 − 1 is taken, and nothing else changes.
#[test]
fn a_checkpoint_numbered_not_below_2_63_is_refused_as_too_large() {
    let answers = [
        held().recorded(checkpoint(PAST)),
        Anchored::default().recorded(checkpoint(PAST)),
    ];
    let last = Anchored::default().recorded(checkpoint(PAST - 1));

    assert_eq!(answers, [Err(Error::TooLarge), Err(Error::TooLarge)]);
    let expected = Anchored {
        checkpoint: Some(checkpoint(PAST - 1)),
        ..Anchored::default()
    };
    assert_eq!(last, Ok(expected));
}
