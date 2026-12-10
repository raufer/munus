// SPDX-License-Identifier: Apache-2.0
//! The journey `taken-never-shown` through the driver in memory: it holds where the driver does
//! what the kit expects, and comes to what each flaw makes of it.

use munus_kit::Invariant;
use munus_kit::journey::{Journey, Under};

use crate::ideal::{Flaw, journey, ran};

/// The journey.
fn taken() -> &'static Journey {
    journey("taken-never-shown")
}

/// The journey holds `shown-before-done` and `endings-reach-the-sender`, and runs under nothing.
///
/// Scenario: the journey as the kit lists it.
///
/// Expected behavior:
/// - it holds the two invariants, in that order;
/// - it runs under nothing alone.
#[test]
fn the_taken_journey_holds_two_invariants_under_nothing() {
    assert_eq!(
        taken().holds,
        [Invariant::ShownBeforeDone, Invariant::EndingsReachTheSender]
    );
    assert_eq!(taken().under, [Under::Nothing]);
}

/// Through a driver that does what the kit expects, the journey holds.
///
/// Scenario: the driver in memory with no flaw.
///
/// Expected behavior:
/// - the run holds.
#[test]
fn the_taken_journey_holds_through_a_driver_that_does_what_the_kit_expects() {
    assert_eq!(ran(taken(), Flaw::None), [("held", "")]);
}

/// A take that ends its task breaks the journey at the first read after the take.
///
/// Scenario: the driver in memory whose take ends its task, completed.
///
/// Expected behavior:
/// - the run breaks at the read of the recipient after the take, where no task waits and one was
///   due.
#[test]
fn a_take_that_ends_the_task_breaks_the_journey_after_the_take() {
    assert_eq!(
        ran(taken(), Flaw::TakenIsDone),
        [("broke", "read the recipient after the take")]
    );
}

/// What waits counted from the sends breaks the journey after the pass.
///
/// Scenario: the driver in memory that answers how many tasks wait from the sends it answered.
///
/// Expected behavior:
/// - the run breaks at the read of the recipient after the pass, where the task that expired
///   still reads as waiting.
#[test]
fn what_waits_counted_from_the_sends_breaks_the_journey_after_the_pass() {
    assert_eq!(
        ran(taken(), Flaw::WaitingFromMemory),
        [("broke", "read the recipient after the pass")]
    );
}

/// A courier that writes nothing, or ends a task before its deadline, breaks the journey at the
/// read that shows it.
///
/// Scenario: the driver in memory whose courier writes nothing; then the one whose courier ends
/// every open task at any pass.
///
/// Expected behavior:
/// - the courier that writes nothing breaks the run at the read after the pass past the
///   deadline;
/// - the courier that ends early breaks it at the read after the pass before the deadline.
#[test]
fn a_courier_that_writes_nothing_or_ends_early_breaks_the_journey() {
    assert_eq!(
        ran(taken(), Flaw::NeverDue),
        [("broke", "read after the pass")]
    );
    assert_eq!(
        ran(taken(), Flaw::ExpiresEarly),
        [("broke", "read after the pass before the deadline")]
    );
}
