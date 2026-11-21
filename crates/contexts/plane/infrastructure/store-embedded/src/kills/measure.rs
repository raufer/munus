// SPDX-License-Identifier: Apache-2.0
//! A measuring run of the three kill tests, many times each and all at once on the hosted runner,
//! which a later commit takes out: each test runs its harness a number of times and ends in a
//! failed assertion whose words give what every run answered, so that the run's report keeps
//! them. The runs at once are their own load.

use std::collections::BTreeMap;
use std::sync::PoisonError;

use store_suite::Ran;
use store_suite::kills::{self, Acknowledges, Harness};

use super::{EVERY_CHANGE, Files, Journal, child, drive};

/// Runs the harness `runs` times as the test named runs it, with the seed given, and fails with
/// what the runs answered: how many held, each finding and how often, how many kills fell inside
/// a step, and where the kills fell by the last thing each child said.
fn measure(test: &'static str, journal: Journal, acknowledges: Acknowledges, seed: u64, runs: u32) {
    let factory = Files::new(test, journal);
    let harness = Harness {
        seed,
        ..EVERY_CHANGE
    };
    let mut answers: BTreeMap<String, u32> = BTreeMap::new();
    let mut inside = Vec::new();
    for _ in 0..runs {
        let (ran, tally) = drive(kills::tallied(&factory, &harness, acknowledges));
        let answer = match ran {
            Ok(Ran::Held) => "held".to_owned(),
            Ok(other) => format!("{other:?}"),
            Err(broken) => broken.found,
        };
        *answers.entry(answer).or_default() += 1;
        inside.push(tally.inside.to_string());
    }
    let fell = factory
        .fell
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let mut by: BTreeMap<&str, usize> = BTreeMap::new();
    for each in &fell {
        *by.entry(each).or_default() += 1;
    }
    let answered: Vec<String> = answers
        .iter()
        .map(|(answer, count)| format!("{count} x {answer}"))
        .collect();
    let measured = format!(
        "MEASURE {test} seed={seed} runs={runs} answers=[{}] inside=[{}] fell={by:?} kills={}",
        answered.join(" | "),
        inside.join(","),
        fell.len()
    );
    assert_eq!(measured, "", "{measured}");
}

/// Writes one measuring test for each name given, each first asking whether it is the child.
macro_rules! measuring {
    ($($name:ident: $journal:expr, $acknowledges:expr, $seed:expr, $runs:expr;)*) => {$(
        #[test]
        fn $name() {
            if child($journal) {
                return;
            }
            measure(
                concat!("kills::measure::", stringify!($name)),
                $journal,
                $acknowledges,
                $seed,
                $runs,
            );
        }
    )*};
}

measuring! {
    off_1: Journal::Off, Acknowledges::AfterTheCommit, 1, 25;
    off_2: Journal::Off, Acknowledges::AfterTheCommit, 1, 25;
    off_3: Journal::Off, Acknowledges::AfterTheCommit, 1, 25;
    off_4: Journal::Off, Acknowledges::AfterTheCommit, 1, 25;
    off_5: Journal::Off, Acknowledges::AfterTheCommit, 6, 25;
    off_6: Journal::Off, Acknowledges::AfterTheCommit, 6, 25;
    off_7: Journal::Off, Acknowledges::AfterTheCommit, 6, 25;
    off_8: Journal::Off, Acknowledges::AfterTheCommit, 6, 25;
    early_1: Journal::Kept, Acknowledges::BeforeTheCommit, 1, 25;
    early_2: Journal::Kept, Acknowledges::BeforeTheCommit, 1, 25;
    early_3: Journal::Kept, Acknowledges::BeforeTheCommit, 1, 25;
    early_4: Journal::Kept, Acknowledges::BeforeTheCommit, 1, 25;
    early_5: Journal::Kept, Acknowledges::BeforeTheCommit, 1, 25;
    early_6: Journal::Kept, Acknowledges::BeforeTheCommit, 1, 25;
    early_7: Journal::Kept, Acknowledges::BeforeTheCommit, 1, 25;
    early_8: Journal::Kept, Acknowledges::BeforeTheCommit, 1, 25;
    held_01: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_02: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_03: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_04: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_05: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_06: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_07: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_08: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_09: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_10: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_11: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_12: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_13: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_14: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_15: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_16: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_17: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_18: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_19: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_20: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_21: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_22: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_23: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_24: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_25: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_26: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_27: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_28: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_29: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_30: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_31: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_32: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_33: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_34: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_35: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_36: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_37: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_38: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_39: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_40: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_41: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_42: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_43: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_44: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_45: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_46: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_47: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_48: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_49: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
    held_50: Journal::Kept, Acknowledges::AfterTheCommit, 1, 2;
}
