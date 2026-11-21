// SPDX-License-Identifier: Apache-2.0
//! What a run of walks says: the finding of a walk that differed, which names its seed, and its
//! notes, the census the most first.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use replay::walk::live::{Census, Ended, Walked};
use replay::walk::run::{Asked, finding, notes};

/// The census of a run is its walks' censuses added up, each count by its words.
///
/// Scenario: two walks' censuses: the first kept 3 steps, withdrew 2 at the courier, left a read of
/// a head unread, left two reads of a seat unread that it had answered before, and was given one
/// release as a known difference; the second kept 4 steps, withdrew one at the courier and one at
/// the clock, left one read of a seat unread that it had answered, and was given one release
/// (§13).
///
/// Expected behavior:
/// - the two added up kept 7 steps, withdrew 3 at the courier and one at the clock, left one read
///   unread first and three answered before, and were given two releases.
#[test]
fn a_run_s_census_is_its_walks_censuses_added_up() {
    let words = |counts: &[(&str, u64)]| -> BTreeMap<String, u64> {
        counts
            .iter()
            .map(|(what, count)| ((*what).to_owned(), *count))
            .collect()
    };
    let mut run = Census {
        kept: 3,
        withdrawn: words(&[("courier", 2)]),
        unread: words(&[("read head", 1)]),
        answered: words(&[("read seat", 2)]),
        known: words(&[("a release", 1)]),
    };
    run.add(&Census {
        kept: 4,
        withdrawn: words(&[("courier", 1), ("time", 1)]),
        unread: BTreeMap::new(),
        answered: words(&[("read seat", 1)]),
        known: words(&[("a release", 1)]),
    });

    assert_eq!(
        run,
        Census {
            kept: 7,
            withdrawn: words(&[("courier", 3), ("time", 1)]),
            unread: words(&[("read head", 1)]),
            answered: words(&[("read seat", 3)]),
            known: words(&[("a release", 2)]),
        }
    );
}

/// A walk that differed is one finding that names its file, its line, its seed, the step and
/// observation, both answers, and how to replay it from its file or its seed; a walk that ran to
/// its end is none.
///
/// Scenario: the walk of seed 2, of 60 steps, written to `walks/walk-2.jsonl`, that differed at
/// its line 16, step 15's outcome, where the model observed `refused` and the kernel gave
/// `admitted`; and the same walk run to its end.
///
/// Expected behavior:
/// - the walk that differed gives that one finding, whole;
/// - the walk that ran to its end gives none.
#[test]
fn a_walk_that_differed_is_one_finding_that_names_its_seed_and_how_to_replay_it() {
    let differed = Walked {
        lines: Vec::new(),
        ended: Ended::Differed {
            line: 16,
            at: "step 15 outcome".to_owned(),
            why: "expected \"refused\", got \"admitted\"".to_owned(),
        },
        census: Census::default(),
    };
    let ran = Walked {
        ended: Ended::Walked,
        ..differed.clone()
    };
    let path = Path::new("walks/walk-2.jsonl");

    assert_eq!(
        finding(path, 2, 60, &differed).as_deref(),
        Some(
            "[replay] walks/walk-2.jsonl:16: The walk of seed 2 differed from the model at step 15 outcome: expected \"refused\", got \"admitted\". — fix: Replay it alone with `cargo run -q -p replay -- walks/walk-2.jsonl`, or walk the seed again with `cargo run -q -p replay -- --walk 2 --steps 60 --record <folder>`, and mend what gave the observation, never the walk, which is what the model observed."
        )
    );
    assert_eq!(finding(path, 2, 60, &ran), None);
}

/// A run's notes give its counts first, how many of the reads left unread were answered before
/// among them, then each reason a step was withdrawn, a read left unread first or after an
/// answer, and a step known to differ, the most counted first and those counted alike by their
/// words.
///
/// Scenario: a run of the seeds 100 to 104, one of which differed, whose census kept 90 steps,
/// withdrew 7 at the courier, 7 at the clock and 2 at a role declared again, left 3 reads of a
/// head unread at the step that stated them first, left 2 reads of a seat unread that an earlier
/// step had answered, and was given one release as a known difference (§8.1, §13).
///
/// Expected behavior:
/// - the first note says 5 reads left unread, 2 of them answered before;
/// - then come `courier`, the clock and the role declared again, the reads of a head, the reads
///   of a seat answered before, and the known difference.
#[test]
fn a_run_s_notes_give_its_counts_then_its_census_the_most_counted_first() {
    let census = Census {
        kept: 90,
        withdrawn: BTreeMap::from([
            ("time".to_owned(), 7),
            ("courier".to_owned(), 7),
            ("act rule: a role declared again".to_owned(), 2),
        ]),
        unread: BTreeMap::from([(
            "read head: a thing that no party attends to read".to_owned(),
            3,
        )]),
        answered: BTreeMap::from([(
            "read seat: what fell due on a task past its deadline".to_owned(),
            2,
        )]),
        known: BTreeMap::from([("§8.1, step 4: a release".to_owned(), 1)]),
    };
    let asked = Asked {
        first: 100,
        last: 104,
        steps: 60,
        record: PathBuf::from("walks"),
    };

    assert_eq!(
        notes(&census, 1, &asked),
        [
            "5 walks, 90 steps kept: 1 differed; 16 steps withdrawn and 5 reads left unread as not built, 2 of them answered before, and 1 steps known to differ",
            "withdrawn 7: courier",
            "withdrawn 7: time",
            "withdrawn 2: act rule: a role declared again",
            "unread 3: read head: a thing that no party attends to read",
            "unread, answered before 2: read seat: what fell due on a task past its deadline",
            "known 1: §8.1, step 4: a release",
        ]
    );
}
