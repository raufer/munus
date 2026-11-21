// SPDX-License-Identifier: Apache-2.0
//! The measures (§1.4): each one's law on runs drawn from a seed, what each reads, and which
//! entries a window holds.

use std::collections::BTreeSet;

use munus_kernel::ledger::measure::{Fraction, Kind, Summary, folded, holds, summed};
use munus_kernel::shape::ledger::{Name, Time, Window};
use munus_kernel::shape::parties::Principal;

use crate::ledger::properties::joins;
use crate::ledger::seeded::Seeded;

/// Every kind of §1.4's closed list.
const KINDS: [Kind; 8] = [
    Kind::Exists,
    Kind::Count,
    Kind::Distinct,
    Kind::Sum,
    Kind::Ratio,
    Kind::Depth,
    Kind::Age,
    Kind::Position,
];

/// Returns the summary of one entry of `kind`, drawn from `seeded`.
fn one(kind: Kind, seeded: &mut Seeded) -> Summary {
    match kind {
        Kind::Exists => Summary::Exists(1),
        Kind::Count => Summary::Count(1),
        Kind::Distinct => Summary::Distinct(BTreeSet::from([Principal(Name(format!(
            "p{}",
            seeded.below(5)
        )))])),
        Kind::Sum => Summary::Sum(seeded.amount(50)),
        Kind::Ratio => Summary::Ratio {
            passed: seeded.amount(2),
            all: 1,
        },
        Kind::Depth => Summary::Depth(Some(seeded.amount(9))),
        Kind::Age => Summary::Age(Some(Time(seeded.below(1000)))),
        Kind::Position => {
            let at = Time(seeded.below(1000));
            if seeded.one_in(2) {
                Summary::entered(at)
            } else {
                Summary::left(at)
            }
        }
    }
}

/// Each measure's summary of two runs joined is the two runs' summaries combined.
///
/// Scenario: for each of the eight kinds of §1.4's closed list, 500 runs drawn from the seeds 0
/// to 499, each of up to 12 entries of that kind, split at a point drawn from the same seed: a
/// count, a sum, distinct principals among five, ratios of one count, depths, ages and entries
/// into and out of a position (§1.4).
///
/// Expected behavior:
/// - for every kind and every run, the summary of the run joined is the two parts' summaries
///   combined, and the empty summary changes it on neither side.
#[test]
fn each_measure_s_summary_of_two_runs_joined_is_the_two_combined() {
    for kind in KINDS {
        for seed in 0..500 {
            let mut seeded = Seeded::new(seed);
            let run: Vec<_> = (0..seeded.below(13))
                .map(|_| one(kind, &mut seeded))
                .collect();
            let split =
                usize::try_from(seeded.below(u64::try_from(run.len()).unwrap() + 1)).unwrap();
            let (earlier, later) = run.split_at(split);
            assert_eq!(joins(kind, earlier, later), Ok(()), "seed {seed}");
        }
    }
}

/// Summaries of two kinds do not combine.
///
/// Scenario: a count and a sum, of the same number, each a run of one entry (§1.4).
///
/// Expected behavior:
/// - neither combines with the other, and a run that holds both folds to nothing.
#[test]
fn summaries_of_two_kinds_do_not_combine() {
    let (count, sum) = (Summary::Count(3), Summary::Sum(3));

    assert_eq!((count.combine(&sum), sum.combine(&count)), (None, None));
    assert_eq!(folded(Kind::Count, &[count, sum]), None);
}

/// Each measure reads what §1.4 says it counts.
///
/// Scenario: a table of runs read at time 100, one for each kind: two records of a kind; three
/// entries counted; ana, bo and ana; amounts 4 and 6; one of two passed, and a ratio of none;
/// depths 2 and 5; starts at 30 and 70; a stay in a position from 10 to 40 and one open since
/// 90 (§1.4).
///
/// Expected behavior:
/// - each reads, with no rounding: exists 1; 3; 2 principals; 10; 1 over 2, and 0 where none
///   was counted; 5; an age of 70; and 40 in the position.
#[test]
fn each_measure_reads_what_it_counts() {
    let principal = |name: &str| Principal(Name(name.to_owned()));
    let whole = |over| Fraction { over, under: 1 };
    let cases = [
        (
            Kind::Exists,
            vec![Summary::Exists(1), Summary::Exists(1)],
            whole(1),
        ),
        (Kind::Count, vec![Summary::Count(1); 3], whole(3)),
        (
            Kind::Distinct,
            ["ana", "bo", "ana"]
                .map(|name| Summary::Distinct(BTreeSet::from([principal(name)])))
                .to_vec(),
            whole(2),
        ),
        (Kind::Sum, vec![Summary::Sum(4), Summary::Sum(6)], whole(10)),
        (
            Kind::Ratio,
            vec![
                Summary::Ratio { passed: 1, all: 1 },
                Summary::Ratio { passed: 0, all: 1 },
            ],
            Fraction { over: 1, under: 2 },
        ),
        (Kind::Ratio, Vec::new(), whole(0)),
        (
            Kind::Depth,
            vec![Summary::Depth(Some(2)), Summary::Depth(Some(5))],
            whole(5),
        ),
        (
            Kind::Age,
            vec![Summary::Age(Some(Time(70))), Summary::Age(Some(Time(30)))],
            whole(70),
        ),
        (
            Kind::Position,
            vec![
                Summary::entered(Time(10)),
                Summary::left(Time(40)),
                Summary::entered(Time(90)),
            ],
            whole(40),
        ),
    ];

    for (kind, run, read) in cases {
        assert_eq!(
            folded(kind, &run).map(|run| run.read(Time(100))),
            Some(read),
            "{kind:?}"
        );
    }
}

/// A window holds what was recorded less than its length before, or from its start and before
/// its end, and the read of a group sums what it holds.
///
/// Scenario: amounts 1, 2, 4 and 8 appended to one group at the times 0, 40, 99 and 100, read at
/// time 100 over a rolling window of 60 seconds and one of 100, and over the fixed window from
/// 40 to 100 (§1.4, §6.2).
///
/// Expected behavior:
/// - the rolling window of 60 holds 99 and 100, and not 40, recorded exactly its length before,
///   nor 0: its sum is 12;
/// - the rolling window of 100 holds 40, 99 and 100, and not 0, recorded exactly its length
///   before: its sum is 14;
/// - the fixed window holds 40 and 99, and not its end, 100: its sum is 6.
#[test]
fn a_window_holds_what_was_recorded_less_than_its_length_before_and_the_read_sums_it() {
    let rows = [(Time(0), 1), (Time(40), 2), (Time(99), 4), (Time(100), 8)];
    let now = Time(100);
    let fixed = Window::Fixed {
        from: Time(40),
        to: Time(100),
    };

    assert_eq!(summed(&rows, Window::Rolling(Time(60)), now), 12);
    assert!(!holds(Window::Rolling(Time(100)), now, Time(0)));
    assert_eq!(summed(&rows, Window::Rolling(Time(100)), now), 14);
    assert_eq!(summed(&rows, fixed, now), 6);
}

/// A read holds nothing recorded after the time it is read at, in either kind of window.
///
/// Scenario: amounts 1 and 2 appended to one group at the times 50 and 70, read at time 60,
/// behind the second row, as a replay or a decider given an earlier time reads: over a rolling
/// window of 60 seconds, and over the fixed window from 0 to 100, whose end is past both rows
/// (§1.4, §6.2).
///
/// Expected behavior:
/// - neither window holds the row at 70;
/// - each sums 1, the row at 50 alone.
#[test]
fn a_read_holds_nothing_recorded_after_the_time_it_is_read_at() {
    let rows = [(Time(50), 1), (Time(70), 2)];
    let now = Time(60);
    let windows = [
        Window::Rolling(Time(60)),
        Window::Fixed {
            from: Time(0),
            to: Time(100),
        },
    ];

    for window in windows {
        assert!(!holds(window, now, Time(70)), "{window:?}");
        assert_eq!(summed(&rows, window, now), 1, "{window:?}");
    }
}
