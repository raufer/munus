// SPDX-License-Identifier: Apache-2.0
//! The journey `a-tell-attended` through the driver in memory: it holds where the driver does what
//! the kit expects, and comes to what each flaw makes of it.

use munus_kit::Invariant;
use munus_kit::journey::{Journey, Under};

use crate::ideal::{Flaw, journey, ran};

/// The journey.
fn tell() -> &'static Journey {
    journey("a-tell-attended")
}

/// The journey holds `tells-are-free`, `shown-before-done` and `endings-reach-the-sender`, and
/// runs under nothing.
///
/// Scenario: the journey as the kit lists it.
///
/// Expected behavior:
/// - it holds the three invariants, in that order;
/// - it runs under nothing alone.
#[test]
fn the_tell_journey_holds_three_invariants_under_nothing() {
    assert_eq!(
        tell().holds,
        [
            Invariant::TellsAreFree,
            Invariant::ShownBeforeDone,
            Invariant::EndingsReachTheSender,
        ]
    );
    assert_eq!(tell().under, [Under::Nothing]);
}

/// Through a driver that does what the kit expects, the journey holds.
///
/// Scenario: the driver in memory with no flaw.
///
/// Expected behavior:
/// - the run holds.
#[test]
fn the_tell_journey_holds_through_a_driver_that_does_what_the_kit_expects() {
    assert_eq!(ran(tell(), Flaw::None), [("held", "")]);
}

/// An attend that completes a task no cursor showed breaks the journey after the first turn.
///
/// Scenario: the driver in memory whose attend completes each task its turn fetched, whether or
/// not a cursor showed it.
///
/// Expected behavior:
/// - the run breaks at the read after the turn that showed the task to no one, which is served
///   an ending where none was due.
#[test]
fn an_attend_that_completes_without_a_cursor_breaks_the_journey_after_the_first_turn() {
    assert_eq!(
        ran(tell(), Flaw::AttendWithoutCursor),
        [("broke", "read after a turn that showed it to no one")]
    );
}

/// A cursor that keeps nothing leaves the task open after the second attend, and breaks the
/// journey there.
///
/// Scenario: the driver in memory that keeps no cursor.
///
/// Expected behavior:
/// - the run breaks at the read after the attend, which is served nothing where the ending
///   completed by attention was due.
#[test]
fn a_cursor_that_keeps_nothing_breaks_the_journey_after_the_attend() {
    assert_eq!(
        ran(tell(), Flaw::CursorKeepsNothing),
        [("broke", "read after the attend")]
    );
}

/// A pull answered from what it names breaks the journey at the pull into the ended turn.
///
/// Scenario: the driver in memory that answers a pull with the tasks it names, whatever its turn
/// holds, and refuses none.
///
/// Expected behavior:
/// - the run breaks at the pull into the turn the first attend ended, which is answered where
///   `turn_ended` was due.
#[test]
fn a_pull_answered_from_what_it_names_breaks_the_journey_at_the_ended_turn() {
    assert_eq!(
        ran(tell(), Flaw::PullFromMemory),
        [("broke", "pull into the ended turn")]
    );
}

/// A pull that ends the task it shows, or an ending answered from the deadline, breaks the
/// journey at the first read that shows it.
///
/// Scenario: the driver in memory whose pull ends each task it fetches, completed; then the
/// driver that answers an ending from the deadline it was told.
///
/// Expected behavior:
/// - the pull that ends the task breaks the run at the read after the first turn, which is
///   served an ending where none was due;
/// - the ending from the deadline breaks it at the read after the attend, which is served nothing
///   where the ending completed by attention was due.
#[test]
fn a_pull_that_ends_the_task_or_an_ending_from_the_deadline_breaks_the_journey() {
    assert_eq!(
        ran(tell(), Flaw::ShownIsDone),
        [("broke", "read after a turn that showed it to no one")]
    );
    assert_eq!(
        ran(tell(), Flaw::Remembers),
        [("broke", "read after the attend")]
    );
}

/// A cursor that ends the task by itself breaks the journey at the read after the cursor.
///
/// Scenario: the driver in memory whose cursor ends its task, completed by attention, before the
/// second turn is attended.
///
/// Expected behavior:
/// - the run breaks at the read after the cursor, which is served an ending where none was due.
#[test]
fn a_cursor_that_ends_the_task_breaks_the_journey_at_the_read_after_the_cursor() {
    assert_eq!(
        ran(tell(), Flaw::CursorIsDone),
        [("broke", "read after the cursor")]
    );
}
