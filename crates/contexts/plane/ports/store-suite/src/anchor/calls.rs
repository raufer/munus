// SPDX-License-Identifier: Apache-2.0
//! The calls the anchor's clauses make, in their order, and what each is due to give: the port's
//! rule on what the anchor held before it.

use kernel::shape::ledger::{Generation, Name, Revision};
use store::{Advance, Anchored, Checkpoint, Count, Era, Error};

use crate::fixture::space;

/// The least number an anchor holds no value at: 2^63, past what a store's integer holds.
const PAST: u64 = 1 << 63;

/// The greatest number an anchor holds.
const LAST: u64 = PAST - 1;

/// Names one call of an anchor and what it carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Call {
    /// An advance.
    Advance(Advance),
    /// The record of a checkpoint.
    Record(Checkpoint),
}

impl Call {
    /// Returns what the call is due to give an anchor that holds `held`: the port's rule on it.
    pub(super) fn due(&self, held: &Anchored) -> Result<Anchored, Error> {
        match self {
            Self::Advance(to) => held.advanced(to),
            Self::Record(checkpoint) => held.recorded(checkpoint.clone()),
        }
    }
}

/// Returns a count of made ids in a space, moved to `next`.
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

/// Returns the advance of the era alone.
fn era(era: u64) -> Call {
    Call::Advance(Advance {
        era: Some(Era(era)),
        ..Advance::default()
    })
}

/// Returns the advance of the generations given alone.
fn generations(each: &[(&str, u64)]) -> Call {
    Call::Advance(Advance {
        generations: each
            .iter()
            .map(|(name, generation)| (space(name), Generation(*generation)))
            .collect(),
        ..Advance::default()
    })
}

/// Returns the advance of the counts given alone.
fn counts(each: &[(&str, &str, u64)]) -> Call {
    Call::Advance(Advance {
        counts: each
            .iter()
            .map(|(name, kind, next)| count(name, kind, *next))
            .collect(),
        ..Advance::default()
    })
}

/// Returns the advance of the highest revisions issued given alone.
fn issued(each: &[(&str, u64)]) -> Call {
    Call::Advance(Advance {
        issued: each
            .iter()
            .map(|(name, revision)| (space(name), Revision(*revision)))
            .collect(),
        ..Advance::default()
    })
}

/// Returns the advance to era 3, with space `a` at generation 2, its count of tasks at 7 and its
/// highest revision issued at 9, and checkpoint 5: what an anchor holds before a clause's cases.
pub(super) fn held_first() -> (Advance, Checkpoint) {
    let advance = Advance {
        era: Some(Era(3)),
        generations: vec![(space("a"), Generation(2))],
        counts: vec![count("a", "task", 7)],
        issued: vec![(space("a"), Revision(9))],
    };
    (advance, checkpoint(5))
}

/// Returns the cases of the port's rule, in the order one anchor is given them.
pub(super) fn the_rule_s_cases() -> Vec<Call> {
    let (first, five) = held_first();
    vec![
        Call::Record(checkpoint(0)),
        Call::Advance(first),
        Call::Record(five),
        Call::Advance(Advance {
            era: Some(Era(4)),
            generations: vec![(space("b"), Generation(1))],
            counts: vec![count("a", "set", 1)],
            issued: Vec::new(),
        }),
        era(3),
        era(4),
        generations(&[("a", 1)]),
        generations(&[("a", 2)]),
        generations(&[("c", 0)]),
        counts(&[("a", "task", 6)]),
        counts(&[("a", "task", 7)]),
        counts(&[("a", "gated", 0)]),
        issued(&[("a", 8)]),
        issued(&[("a", 9)]),
        issued(&[("c", 0)]),
        Call::Advance(Advance {
            era: Some(Era(5)),
            generations: vec![(space("b"), Generation(2)), (space("a"), Generation(1))],
            counts: Vec::new(),
            issued: Vec::new(),
        }),
        Call::Advance(Advance {
            era: Some(Era(5)),
            generations: vec![(space("a"), Generation(3))],
            counts: vec![count("a", "task", 8)],
            issued: vec![(space("b"), Revision(4)), (space("a"), Revision(8))],
        }),
        generations(&[("a", 3), ("a", 3)]),
        generations(&[("a", 3), ("a", 4)]),
        counts(&[("a", "task", 8), ("a", "task", 8)]),
        counts(&[("a", "task", 8), ("a", "task", 9)]),
        issued(&[("a", 10), ("a", 10)]),
        issued(&[("a", 1033), ("b", 4)]),
        issued(&[("a", 1034), ("a", 1035)]),
        Call::Advance(Advance::default()),
        Call::Record(checkpoint(4)),
        Call::Record(Checkpoint {
            number: 5,
            signed: b"other".to_vec(),
        }),
        Call::Record(checkpoint(6)),
    ]
}

/// Returns an advance of every kind of value at its edges, a first checkpoint of no bytes, and a
/// later one at 2^63 − 1 of every byte value.
pub(super) fn edges() -> (Advance, Checkpoint, Checkpoint) {
    let (none, other) = ("", "a\nb é");
    let advance = Advance {
        era: Some(Era(LAST)),
        generations: vec![
            (space(none), Generation(1)),
            (space(other), Generation(LAST)),
        ],
        counts: vec![count(none, none, 1), count(other, "task", LAST)],
        issued: vec![(space(none), Revision(1)), (space(other), Revision(LAST))],
    };
    let empty = Checkpoint {
        number: 0,
        signed: Vec::new(),
    };
    let full = Checkpoint {
        number: LAST,
        signed: (0..=255).collect(),
    };
    (advance, empty, full)
}

/// Returns the calls that name a number not below 2^63, each due to be refused as too large.
pub(super) fn too_large() -> Vec<Call> {
    vec![
        era(PAST),
        generations(&[("a", PAST)]),
        counts(&[("a", "task", PAST)]),
        issued(&[("a", PAST)]),
        counts(&[("b", "set", u64::MAX)]),
        Call::Advance(Advance {
            era: Some(Era(4)),
            issued: vec![(space("a"), Revision(PAST))],
            ..Advance::default()
        }),
        Call::Advance(Advance {
            era: Some(Era(2)),
            counts: vec![count("a", "task", PAST)],
            ..Advance::default()
        }),
        Call::Record(checkpoint(PAST)),
    ]
}
