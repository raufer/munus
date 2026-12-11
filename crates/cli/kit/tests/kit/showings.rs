// SPDX-License-Identifier: Apache-2.0
//! The journeys of the line of showings beside `a-task-set-aside`, through the driver in memory:
//! `two-tasks-set-aside-in-one-pull`, `a-task-worked-in-many-turns` and
//! `a-pull-whose-tasks-are-all-set-aside`. Each holds where the driver does what the kit expects,
//! and breaks at its own step where the driver fails in the way the journey is written to catch.

use munus_kit::Invariant;
use munus_kit::journey::{JOURNEYS, Journey, Under};

use crate::ideal::{Flaw, journey, ran};

/// The three journeys, in the kit's order.
fn three() -> [&'static Journey; 3] {
    [
        journey("two-tasks-set-aside-in-one-pull"),
        journey("a-task-worked-in-many-turns"),
        journey("a-pull-whose-tasks-are-all-set-aside"),
    ]
}

/// The three journeys hold what they say, run under nothing, and start no server again.
///
/// Scenario: the three journeys as the kit lists them.
///
/// Expected behavior:
/// - the two set aside in one pull, and the task worked in many turns, hold `shown-before-done`,
///   `nothing-lost` and `endings-reach-the-sender`; the pull all set aside holds the first two;
/// - each runs under nothing alone, and none starts its server again.
#[test]
fn the_three_journeys_of_the_line_hold_what_they_say_under_nothing() {
    let holds = [
        Invariant::ShownBeforeDone,
        Invariant::NothingLost,
        Invariant::EndingsReachTheSender,
    ];
    let [two, worked, all] = three();

    assert_eq!(two.holds, holds);
    assert_eq!(worked.holds, holds);
    assert_eq!(all.holds, &holds[..2]);
    for journey in [two, worked, all] {
        assert_eq!(journey.under, [Under::Nothing], "{}", journey.word);
        assert!(!journey.restarts, "{}", journey.word);
    }
}

/// Through a driver that does what the kit expects, each of the three holds.
///
/// Scenario: the driver in memory with no flaw; each journey run under nothing.
///
/// Expected behavior:
/// - each run holds.
#[test]
fn the_three_journeys_of_the_line_hold_through_a_driver_that_does_what_the_kit_expects() {
    for journey in three() {
        assert_eq!(ran(journey, Flaw::None), [("held", "")], "{}", journey.word);
    }
}

/// Each flaw these journeys are written for breaks its own journey alone, at its own step.
///
/// Scenario: every journey the kit lists, each under each thing it runs under, through the driver
/// in memory with one of three flaws: a pull that sets aside the first of its tasks at the line
/// alone; a turn that finished keeping the count of showings as it stood; a pull whose tasks are
/// all at the line refused `not_held`.
///
/// Expected behavior:
/// - with the pull that sets aside one, the journeys with a run that does not hold are the two set
///   aside in one pull alone, which breaks at the fourth session's pull, its second task shown a
///   fourth time;
/// - with the finished turn keeping the count, they are the turn that starts the count again
///   alone, which breaks at the second pull after the turn that finished, the task set aside in
///   place of being shown;
/// - with the pull all at the line refused, they are the pull all set aside alone, which breaks at
///   the fourth session's pull, refused where an empty answer was due.
#[test]
fn each_flaw_of_the_line_breaks_its_own_journey_alone_at_its_own_step() {
    for (flaw, word, step) in [
        (
            Flaw::SetsAsideOneAPull,
            "two-tasks-set-aside-in-one-pull",
            "the fourth session's pull",
        ),
        (
            Flaw::FinishedTurnKeepsTheCount,
            "a-finished-turn-starts-the-count-again",
            "a pull after the turn that finished",
        ),
        (
            Flaw::RefusesAPullAllAtTheLine,
            "a-pull-whose-tasks-are-all-set-aside",
            "the fourth session's pull",
        ),
    ] {
        let breaks: Vec<&str> = JOURNEYS
            .iter()
            .filter(|journey| ran(journey, flaw).iter().any(|(came, _)| *came != "held"))
            .map(|journey| journey.word)
            .collect();
        assert_eq!(breaks, [word], "{flaw:?}");
        assert_eq!(ran(journey(word), flaw), [("broke", step)], "{flaw:?}");
    }
}

/// A turn that finished counted towards the line breaks both journeys that hold a finished turn
/// counts for nothing.
///
/// Scenario: every journey the kit lists, each under each thing it runs under, through the driver
/// in memory that counts a turn that finished as one that ended unfinished.
///
/// Expected behavior:
/// - the journeys with a run that does not hold are the task worked in many turns, which breaks at
///   the last turn's pull, and the turn that starts the count again, which breaks at the first
///   pull after it, the task set aside where it was due to be shown.
#[test]
fn a_finished_turn_counted_breaks_both_journeys_of_finished_turns() {
    let breaks: Vec<(&str, Vec<(&str, &str)>)> = JOURNEYS
        .iter()
        .map(|journey| (journey.word, ran(journey, Flaw::CountsFinishedTurns)))
        .filter(|(_, came)| came.iter().any(|(came, _)| *came != "held"))
        .collect();

    assert_eq!(
        breaks,
        [
            (
                "a-task-worked-in-many-turns",
                vec![("broke", "the last turn's pull")]
            ),
            (
                "a-finished-turn-starts-the-count-again",
                vec![("broke", "a pull after the turn that finished")]
            ),
        ]
    );
}
