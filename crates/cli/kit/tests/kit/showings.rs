// SPDX-License-Identifier: Apache-2.0
//! The journeys of the line of showings beside `a-task-set-aside`, through the driver in memory:
//! `two-tasks-set-aside-in-one-pull`, `a-task-worked-in-many-turns`,
//! `a-pull-whose-tasks-are-all-set-aside`, and `a-turn-that-pulled-earlier-finished-later`. Each
//! holds where the driver does what the kit expects, and breaks at its own step where the driver
//! fails in the way the journey is written to catch.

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

/// Each flaw these journeys are written for breaks its own journey alone, at its own step, but
/// where another journey's last pull meets it too.
///
/// Scenario: every journey the kit lists, each under each thing it runs under, through the driver
/// in memory with one of four flaws: a pull that sets aside the first of its tasks at the line
/// alone; a turn that finished keeping the count of showings as it stood; a pull whose tasks are
/// all at the line refused `not_held`; the showings counted in the order their turns ended.
///
/// Expected behavior:
/// - with the pull that sets aside one, the journeys with a run that does not hold are the two set
///   aside in one pull alone, which breaks at the fourth session's pull, its second task shown a
///   fourth time;
/// - with the finished turn keeping the count, they are the turn that starts the count again
///   alone, which breaks at the second pull after the turn that finished, the task set aside in
///   place of being shown;
/// - with the pull all at the line refused, they are the pull all set aside, which breaks at the
///   fourth session's pull, refused where an empty answer was due, and the turn that pulled
///   earlier, whose last pull names its one task at the line;
/// - with the showings counted in the order their turns ended, they are the turn that pulled
///   earlier alone, which breaks at the next session's pull, the task shown where it was due to be
///   set aside.
#[test]
fn each_flaw_of_the_line_breaks_its_own_journey_alone_at_its_own_step() {
    let earlier = "a-turn-that-pulled-earlier-finished-later";
    for (flaw, word, step, also) in [
        (
            Flaw::SetsAsideOneAPull,
            "two-tasks-set-aside-in-one-pull",
            "the fourth session's pull",
            None,
        ),
        (
            Flaw::FinishedTurnKeepsTheCount,
            "a-finished-turn-starts-the-count-again",
            "a pull after the turn that finished",
            None,
        ),
        (
            Flaw::RefusesAPullAllAtTheLine,
            "a-pull-whose-tasks-are-all-set-aside",
            "the fourth session's pull",
            Some(earlier),
        ),
        (
            Flaw::CountsByWhenTurnsEnded,
            earlier,
            "the next session's pull",
            None,
        ),
    ] {
        let breaks: Vec<&str> = JOURNEYS
            .iter()
            .filter(|journey| ran(journey, flaw).iter().any(|(came, _)| *came != "held"))
            .map(|journey| journey.word)
            .collect();
        let due: Vec<&str> = [Some(word), also].into_iter().flatten().collect();
        assert_eq!(breaks, due, "{flaw:?}");
        assert_eq!(ran(journey(word), flaw), [("broke", step)], "{flaw:?}");
    }
}

/// A turn that finished counted towards the line breaks the three journeys that hold a finished
/// turn counts for nothing.
///
/// Scenario: every journey the kit lists, each under each thing it runs under, through the driver
/// in memory that counts a turn that finished as one that ended unfinished.
///
/// Expected behavior:
/// - the journeys with a run that does not hold are the task worked in many turns, which breaks at
///   the last turn's pull, and the turn that starts the count again and the turn that pulled
///   earlier, which each break at the first pull after the turn that finished, the task set aside
///   where it was due to be shown.
#[test]
fn a_finished_turn_counted_breaks_both_journeys_of_finished_turns() {
    let breaks: Vec<(&str, Vec<(&str, &str)>)> = JOURNEYS
        .iter()
        .map(|journey| (journey.word, ran(journey, Flaw::CountsFinishedTurns)))
        .filter(|(_, came)| came.iter().any(|(came, _)| *came != "held"))
        .collect();

    let after = vec![("broke", "a pull after the turn that finished")];
    assert_eq!(
        breaks,
        [
            (
                "a-task-worked-in-many-turns",
                vec![("broke", "the last turn's pull")]
            ),
            ("a-finished-turn-starts-the-count-again", after.clone()),
            ("a-turn-that-pulled-earlier-finished-later", after),
        ]
    );
}

/// The turn that pulled earlier holds what it says, run under nothing, and holds through a driver
/// that does what the kit expects.
///
/// Scenario: the journey `a-turn-that-pulled-earlier-finished-later` as the kit lists it, then run
/// through the driver in memory with no flaw.
///
/// Expected behavior:
/// - it holds `nothing-lost` and `endings-reach-the-sender`, runs under nothing alone, and starts
///   no server again;
/// - its run holds.
#[test]
fn the_turn_that_pulled_earlier_holds_what_it_says_through_a_driver_that_does_what_the_kit_expects()
{
    let earlier = journey("a-turn-that-pulled-earlier-finished-later");

    assert_eq!(
        earlier.holds,
        [Invariant::NothingLost, Invariant::EndingsReachTheSender]
    );
    assert_eq!(earlier.under, [Under::Nothing]);
    assert!(!earlier.restarts);
    assert_eq!(ran(earlier, Flaw::None), [("held", "")]);
}
