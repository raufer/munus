// SPDX-License-Identifier: Apache-2.0
//! The proof of the harness that ends a process: it fails against a store that has built
//! nothing, is not run on a store that lacks durability, refuses a harness that asks no kill
//! inside a step, and breaks on a child that stops, ends by itself or says its words out of
//! order.

use std::sync::PoisonError;

use munus_store_suite::kills::{self, Acknowledges, Clause, Ended, Harness, Word, Workload};
use munus_store_suite::{Broken, Ran};
use store::Capability;

use crate::ready;
use crate::unbuilt::Unbuilt;

/// The harness the proof runs: ten kills, five on each place, five of them inside a step.
const HARNESS: Harness = Harness {
    kills: 10,
    per_place: 5,
    spins: 0,
    inside: 5,
    seed: 1,
    workload: Workload::Plain,
};

/// Returns how the harness's one clause ran on the factory, with the harness given.
fn ran(factory: &Unbuilt, harness: &Harness) -> Result<Ran, Broken> {
    ready(kills::acknowledged_steps_outlive_the_end_of_their_process(
        factory,
        harness,
        Acknowledges::AfterTheCommit,
    ))
}

/// The harness fails against a store that has built nothing, naming its first kill.
///
/// Scenario: a factory of stores that have built nothing and lack no capability, whose children
/// cannot be started, run through every clause of the harness.
///
/// Expected behavior:
/// - its one clause breaks, under its name and sentence;
/// - what it found names the first kill, of ten, the seed, and that `start` was not built.
#[test]
fn the_harness_fails_against_a_store_that_has_built_nothing() {
    let factory = Unbuilt::lacking(&[]);

    let run = ready(kills::every(
        &factory,
        &HARNESS,
        Acknowledges::AfterTheCommit,
    ));

    let clause = Clause::AcknowledgedStepsOutliveTheEndOfTheirProcess;
    let broken = run.broken();
    assert_eq!(
        broken
            .iter()
            .map(|broken| (broken.clause, broken.holds))
            .collect::<Vec<_>>(),
        [(clause.name(), clause.holds())]
    );
    let found = broken.first().map_or("", |broken| broken.found.as_str());
    assert!(
        found.starts_with("kill 0 of 10, seed 1, aimed at step "),
        "{found}"
    );
    assert!(
        found.ends_with("after the child said []: `start` answered `not_built`"),
        "{found}"
    );
}

/// A store that lacks durability is not run on the harness, and no child is started.
///
/// Scenario: a factory of stores that have built nothing and say they lack durability, whose
/// every store and child keeps the calls it is asked in one list.
///
/// Expected behavior:
/// - the clause is not run, with durability lacked;
/// - no call was asked, and no child started.
#[test]
fn a_store_that_lacks_durability_is_not_run_on_the_harness() {
    let factory = Unbuilt::lacking(&[Capability::Durability]);

    let run = ran(&factory, &HARNESS);

    assert_eq!(run, Ok(Ran::Lacked(Capability::Durability)));
    let asked = factory
        .asked()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert_eq!(asked, Vec::<&str>::new());
}

/// A harness that asks no kill inside a step, no kill, or no kill on each place is broken.
///
/// Scenario: the proof's harness with no kill due inside a step, with no kill, and with none on
/// each place, run on a factory of stores that have built nothing; what varies is the number
/// that is 0.
///
/// Expected behavior:
/// - each breaks, saying the three numbers and that none may be 0;
/// - no child is started.
#[test]
fn a_harness_that_asks_no_kill_inside_a_step_is_broken() {
    let factory = Unbuilt::lacking(&[]);
    let harnesses = [
        Harness {
            inside: 0,
            ..HARNESS
        },
        Harness {
            kills: 0,
            ..HARNESS
        },
        Harness {
            per_place: 0,
            ..HARNESS
        },
    ];

    let found: Vec<_> = harnesses
        .iter()
        .map(|harness| ran(&factory, harness).map_err(|broken| broken.found))
        .collect();

    assert_eq!(
        found,
        [
            Err(
                "the harness asks 10 kills, 5 on each place, 0 inside a step: none may be 0, or \
                 nothing is held"
                    .to_owned()
            ),
            Err(
                "the harness asks 0 kills, 5 on each place, 5 inside a step: none may be 0, or \
                 nothing is held"
                    .to_owned()
            ),
            Err(
                "the harness asks 10 kills, 0 on each place, 5 inside a step: none may be 0, or \
                 nothing is held"
                    .to_owned()
            ),
        ]
    );
    let asked = factory
        .asked()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert!(!asked.contains(&"start"), "{asked:?}");
}

/// A child that stops, ends by itself or says its words out of order is broken before the store
/// is checked, and one that does none of these meets the store's own check.
///
/// Scenario: children of a factory of stores that have built nothing, each saying a script: an
/// opening and a stop; an opening and a begun step, ended by itself; a begun step with no
/// opening; and an opening and a begun step, ended by the signal. What varies is the script.
///
/// Expected behavior:
/// - the first breaks saying the child stopped and why;
/// - the second, that the child ended by itself;
/// - the third, that its first word is not its opening;
/// - the fourth reaches the store's own check, which answered that it is not built.
#[test]
fn a_child_that_stops_ends_by_itself_or_says_its_words_out_of_order_is_broken() {
    let stop = Word::Stopped("`commit` answered `not_built`".to_owned());
    let scripts = [
        (vec![Word::Opened(0), stop], true),
        (vec![Word::Opened(0), Word::Begun(1)], false),
        (vec![Word::Begun(1)], true),
        (vec![Word::Opened(0), Word::Begun(1)], true),
    ];

    let found: Vec<String> = scripts
        .into_iter()
        .map(|(said, killed)| {
            let ran = ran(&Unbuilt::scripted(Ended { said, killed }), &HARNESS);
            ran.map_or_else(|broken| broken.found, |held| format!("{held:?}"))
        })
        .collect();

    let ends = [
        "the child stopped before it was ended: `commit` answered `not_built`",
        "the child ended by itself before it was ended",
        "the child said `begun 1` first, where it opens first",
        "`sound` answered `not_built`",
    ];
    for (found, end) in found.iter().zip(ends) {
        assert!(found.ends_with(end), "{found}");
    }
}

/// A child is ended at its drawn aim, and one that acknowledges before the commit once it has
/// acknowledged its fourth step and said that it holds there, whatever was drawn.
///
/// Scenario: children of a factory of stores that have built nothing, ended by the signal; the
/// harness of ten kills with the seed 1, whose first kill draws the step 40 and no spin. One
/// child that acknowledges after the commit says its opening, four steps begun and acknowledged
/// and a fifth begun. Two that acknowledge before it say the same up to `acknowledged 4`, and
/// then one says that it holds inside step 4, and the other begins step 5 in its place. What
/// varies is the child.
///
/// Expected behavior:
/// - the child that acknowledges after the commit is ended once it has said all ten words,
///   aimed at step 40, and meets the store's own check;
/// - the one that holds is ended once it has said it holds, aimed at step 4, and meets the
///   store's own check;
/// - the one that begins step 5 in its place is broken, saying so, before the store is checked.
#[test]
fn a_child_is_ended_at_its_drawn_aim_and_one_that_acknowledges_first_once_it_holds() {
    let mut opened = vec![Word::Opened(0)];
    for k in 1..=4 {
        opened.extend([Word::Begun(k), Word::Acknowledged(k)]);
    }
    let then = |word: Word| {
        let mut said = opened.clone();
        said.push(word);
        said
    };
    let children = [
        (Acknowledges::AfterTheCommit, then(Word::Begun(5))),
        (Acknowledges::BeforeTheCommit, then(Word::Held(4))),
        (Acknowledges::BeforeTheCommit, then(Word::Begun(5))),
    ];

    let ended: Vec<(String, Vec<&str>)> = children
        .into_iter()
        .map(|(acknowledges, said)| {
            let factory = Unbuilt::scripted(Ended { said, killed: true });
            let ran = ready(kills::acknowledged_steps_outlive_the_end_of_their_process(
                &factory,
                &HARNESS,
                acknowledges,
            ));
            let asked = factory
                .asked()
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            (
                ran.map_or_else(|broken| broken.found, |held| format!("{held:?}")),
                asked,
            )
        })
        .collect();

    let calls = |words: usize, checked: bool| {
        let mut calls = vec!["start"];
        calls.extend(std::iter::repeat_n("said", words));
        calls.push("end");
        calls.extend(checked.then_some("sound"));
        calls
    };
    let found = |aim: u64, last: &str, end: &str| {
        format!(
            "kill 0 of 10, seed 1, aimed at step {aim} with 0 spins, after the child said \
             [`acknowledged 3`, `begun 4`, `acknowledged 4`, `{last}`]: {end}"
        )
    };
    let unbuilt = "`sound` answered `not_built`";
    assert_eq!(
        ended,
        [
            (found(40, "begun 5", unbuilt), calls(10, true)),
            (found(4, "held 4", unbuilt), calls(10, true)),
            (
                found(
                    4,
                    "begun 5",
                    "the child said `begun 5` after `acknowledged 4`, where it holds"
                ),
                calls(10, false)
            ),
        ]
    );
}
