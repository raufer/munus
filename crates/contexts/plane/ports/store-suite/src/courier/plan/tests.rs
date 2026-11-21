// SPDX-License-Identifier: Apache-2.0
//! The courier's plans against the judgment of what is due: what each plan asks is what a right
//! store answers from what the plan wrote, so that the plans and the judgment cannot drift apart.

use std::collections::BTreeMap;

use kernel::shape::ledger::Time;
use store::Due;

use super::{Stage, answer, asked, moved, signalled, spread};
use crate::fixture::{id, space};
use crate::judge;

/// Returns every plan of the courier's clauses, by name, with the far time of the first.
fn plans() -> [(&'static str, Vec<Stage>); 4] {
    [
        ("asked", asked(1_000_007)),
        ("spread", spread()),
        ("moved", moved()),
        ("signalled", signalled()),
    ]
}

/// Returns what a right store holds due after each stage of a plan, the earliest first, and
/// whether any limit asked cuts between two items due at one time.
fn replayed(plan: &[Stage]) -> Vec<(Vec<Vec<Due>>, bool)> {
    let mut facts: BTreeMap<(&str, &str), Option<u64>> = BTreeMap::new();
    let mut signals: BTreeMap<(&str, &str, bool), Option<u64>> = BTreeMap::new();
    let mut stages = Vec::new();
    for stage in plan {
        if !stage.refused {
            for timed in &stage.facts {
                facts.insert((timed.space, timed.id), timed.due);
            }
        }
        for timed in &stage.signals {
            signals.insert((timed.space, timed.id, true), timed.due);
        }
        for timed in &stage.progress {
            signals.insert((timed.space, timed.id, false), timed.due);
        }
        let mut answers = Vec::new();
        let mut cut = false;
        for ask in &stage.asks {
            let kept = signals.iter().map(|((s, about, _), at)| ((*s, *about), at));
            let mut due: Vec<(u64, &str, &str)> = facts
                .iter()
                .map(|(thing, at)| (*thing, at))
                .chain(kept)
                .filter_map(|((s, about), at)| at.map(|at| (at, s, about)))
                .filter(|(at, _, _)| *at <= ask.by)
                .collect();
            due.sort_unstable();
            if let (Some(last), Some(after)) =
                (due.get(ask.limit.wrapping_sub(1)), due.get(ask.limit))
            {
                cut |= last.0 == after.0;
            }
            due.truncate(ask.limit);
            answers.push(
                due.into_iter()
                    .map(|(at, s, about)| Due {
                        space: space(s),
                        about: id(about),
                        at: Time(at),
                    })
                    .collect(),
            );
        }
        stages.push((answers, cut));
    }
    stages
}

/// What each plan asks is what a right store answers from what the plan wrote.
///
/// Scenario: the four plans of the courier's clauses, each replayed as a right store keeps it:
/// the facts of the steps that land and the last value of each signal, and what falls due at or
/// before each time asked, the earliest first, at most its limit.
///
/// Expected behavior:
/// - the judgment of what is due holds each answer the plan states against the replayed one;
/// - no limit asked cuts between two items due at one time.
#[test]
fn what_each_plan_asks_is_what_a_right_store_answers_from_what_it_wrote() {
    for (name, plan) in plans() {
        let replayed = replayed(&plan);

        for (n, (stage, (answers, cut))) in plan.iter().zip(&replayed).enumerate() {
            for (ask, right) in stage.asks.iter().zip(answers) {
                let what = format!("plan `{name}`, stage {n}, by {}", ask.by);
                assert_eq!(judge::due(&what, right, &answer(ask)), Ok(()));
            }
            assert!(!cut, "plan `{name}` cuts a tie at stage {n}");
        }
    }
}

/// No plan names one thing by a due fact and by a signal.
///
/// Scenario: the four plans of the courier's clauses, and every thing each makes due by a fact
/// and by a signal.
///
/// Expected behavior:
/// - no thing of a space is named by both.
#[test]
fn no_plan_names_one_thing_by_a_due_fact_and_by_a_signal() {
    for (name, plan) in plans() {
        let named = |of_signals: bool| -> Vec<(&str, &str)> {
            plan.iter()
                .flat_map(|stage| {
                    if of_signals {
                        [stage.signals.clone(), stage.progress.clone()].concat()
                    } else {
                        stage.facts.clone()
                    }
                })
                .map(|timed| (timed.space, timed.id))
                .collect()
        };

        let (facts, signals) = (named(false), named(true));

        let both: Vec<_> = facts
            .iter()
            .filter(|thing| signals.contains(thing))
            .collect();
        assert_eq!(both, Vec::<&(&str, &str)>::new(), "plan `{name}`");
    }
}

/// An answer by the store's own clock is found by the plan that asks by the time given.
///
/// Scenario: the plan that asks by 2, by a far time and by 0, answered by a store whose clock
/// reads 3 and which gives what is due by its clock whatever time is asked.
///
/// Expected behavior:
/// - each of the three answers is found.
#[test]
fn an_answer_by_the_store_s_own_clock_is_found() {
    let plan = asked(1_000_007);
    let by_its_clock = |ask: &super::Ask| -> Vec<Due> {
        let mut own = ask.clone();
        own.due = [("a", "d1", 1), ("a", "d2", 2), ("a", "d3", 3)].to_vec();
        answer(&own)
    };

    let found: Vec<_> = plan
        .iter()
        .flat_map(|stage| &stage.asks)
        .map(|ask| judge::due("asked", &by_its_clock(ask), &answer(ask)))
        .collect();

    assert_eq!(found.len(), 3);
    assert!(found.iter().all(Result::is_err), "{found:?}");
}
