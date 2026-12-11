// SPDX-License-Identifier: Apache-2.0
//! The journey `a-task-released-twelve-times` through the driver in memory: it holds where the
//! driver does what the kit expects, and breaks where the line of releases is met a release early.

use munus_kit::Invariant;
use munus_kit::journey::{JOURNEYS, Journey, Under};

use crate::ideal::{Flaw, journey, ran};

/// The journey.
fn released() -> &'static Journey {
    journey("a-task-released-twelve-times")
}

/// The journey holds `nothing-lost` and `endings-reach-the-sender`, runs under nothing, and starts
/// no server again.
///
/// Scenario: the journey as the kit lists it.
///
/// Expected behavior:
/// - it holds the two invariants, in that order;
/// - it runs under nothing alone, and starts no server again.
#[test]
fn the_released_journey_holds_two_invariants_under_nothing() {
    assert_eq!(
        released().holds,
        [Invariant::NothingLost, Invariant::EndingsReachTheSender]
    );
    assert_eq!(released().under, [Under::Nothing]);
    assert!(!released().restarts);
}

/// Through a driver that does what the kit expects, the journey holds.
///
/// Scenario: the driver in memory with no flaw.
///
/// Expected behavior:
/// - the run holds.
#[test]
fn the_released_journey_holds_through_a_driver_that_does_what_the_kit_expects() {
    assert_eq!(ran(released(), Flaw::None), [("held", "")]);
}

/// A line of releases met a release early breaks this journey alone, at the read before the line.
///
/// Scenario: every journey the kit lists, each under each thing it runs under, through the driver
/// in memory whose line of releases is met at the eleventh.
///
/// Expected behavior:
/// - the journeys with a run that does not hold are this one alone;
/// - it breaks at the read of the sender before the line, told once where nothing was due.
#[test]
fn a_line_of_releases_met_a_release_early_breaks_this_journey_alone() {
    let breaks: Vec<&str> = JOURNEYS
        .iter()
        .filter(|journey| {
            let came = ran(journey, Flaw::ReleasesOneEarly);
            came.iter().any(|(came, _)| *came != "held")
        })
        .map(|journey| journey.word)
        .collect();

    assert_eq!(breaks, ["a-task-released-twelve-times"]);
    assert_eq!(
        ran(released(), Flaw::ReleasesOneEarly),
        [("broke", "read the sender before the line")]
    );
}
