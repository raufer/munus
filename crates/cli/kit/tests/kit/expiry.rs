// SPDX-License-Identifier: Apache-2.0
//! The journey `expiry-to-an-absent-sender` through the driver in memory: it holds where the
//! driver does what the kit expects, and comes to what each flaw makes of it.

use munus_kit::journey::{ANSWERED_OVER, Came, JOURNEYS, Journey, Under};
use munus_kit::{Fault, Invariant};

use crate::ideal::{Flaw, Ideal};

/// What the journey runs under: nothing, the answer lost, the write failed.
const UNDER: [Under; 3] = [
    Under::Nothing,
    Under::Fault(Fault::LoseTheNextAnswer),
    Under::Fault(Fault::FailTheNextCommit),
];

/// The journey.
fn journey() -> &'static Journey {
    JOURNEYS
        .iter()
        .find(|journey| journey.word == "expiry-to-an-absent-sender")
        .unwrap()
}

/// What a run through the driver that fails as `flaw` names came to, under each of [`UNDER`].
fn ran(flaw: Flaw) -> [Came; 3] {
    UNDER.map(|under| (journey().run)(&mut Ideal::with(flaw), under))
}

/// Returns the step at which a run broke, or where it was not built, with the kind.
fn at(came: &Came) -> (&'static str, &'static str) {
    match came {
        Came::Held => ("held", ""),
        Came::Broke { step, .. } => ("broke", step),
        Came::NotBuilt { step, .. } => ("not built", step),
    }
}

/// The journey says what it holds and runs under nothing and each fault.
///
/// Scenario: the journey as the kit lists it.
///
/// Expected behavior:
/// - it holds `nothing-lost` and `endings-reach-the-sender`;
/// - it runs under nothing, under the answer lost and under the write failed, in that order.
#[test]
fn the_expiry_journey_holds_two_invariants_under_nothing_and_each_fault() {
    let journey = journey();

    assert_eq!(
        journey.holds,
        [Invariant::NothingLost, Invariant::EndingsReachTheSender]
    );
    assert_eq!(journey.under, UNDER);
}

/// Through a driver that does what the kit expects, the journey holds under each condition.
///
/// Scenario: the driver in memory with no flaw; the journey run under nothing, under the answer
/// to the courier's write lost, and under that write failed.
///
/// Expected behavior:
/// - each run holds.
#[test]
fn the_expiry_journey_holds_through_a_driver_that_does_what_the_kit_expects() {
    assert_eq!(ran(Flaw::None), [Came::Held, Came::Held, Came::Held]);
}

/// An ending served twice, or the wrong ending, breaks the journey at the first read that shows it.
///
/// Scenario: the driver in memory that serves each ending twice, and then one that ends an
/// expired task as completed; each run under each condition. Where the write failed, the first
/// pass ends nothing, so the read after it shows nothing wrong.
///
/// Expected behavior:
/// - with no fault and with the answer lost, each breaks at the read after the pass;
/// - with the write failed, each breaks at the read after the next pass;
/// - a broken run says what the sender was served and what was due.
#[test]
fn an_ending_served_twice_or_wrong_breaks_the_journey_at_the_read_that_shows_it() {
    for flaw in [Flaw::ServesTwice, Flaw::EndsCompleted] {
        let came = ran(flaw);

        assert_eq!(
            came.each_ref().map(at),
            [
                ("broke", "read after the pass"),
                ("broke", "read after the pass"),
                ("broke", "read after the next pass"),
            ],
            "{flaw:?}"
        );
        let Came::Broke { what, .. } = &came[0] else {
            panic!("{flaw:?}: {came:?}");
        };
        assert!(what.starts_with("the sender was served ["), "{what}");
        assert!(what.ends_with(" where [Expired] was due"), "{what}");
    }
}

/// A driver that answers an ending from what it was told, not from what has ended, breaks the
/// journey where a write failed.
///
/// Scenario: the driver in memory that answers `expired` once the deadline it was told has
/// passed, whatever has ended; each run under each condition.
///
/// Expected behavior:
/// - with no fault and with the answer lost, the runs hold: what it remembers is what ended;
/// - with the write failed, the run breaks at the read after the pass, where nothing has ended.
#[test]
fn a_driver_that_answers_from_memory_breaks_the_journey_where_a_write_failed() {
    assert_eq!(
        ran(Flaw::Remembers).each_ref().map(at),
        [("held", ""), ("held", ""), ("broke", "read after the pass")]
    );
}

/// A fault armed that never falls leaves the run under it not built, never held, and says that
/// the pass was answered and recorded the ending.
///
/// Scenario: the driver in memory that accepts a fault and never injects it; each run under
/// each condition.
///
/// Expected behavior:
/// - with no fault, the run holds;
/// - under each fault, the run is not built at the courier's pass under the fault, which says
///   that the write was answered: the fault never fell on it, or the implementation answered
///   over it.
#[test]
fn a_fault_that_never_falls_leaves_the_run_under_it_not_built() {
    let came = ran(Flaw::DropsTheFault);
    let not_built = || Came::NotBuilt {
        step: "the courier's pass under the fault",
        what: ANSWERED_OVER.to_owned(),
    };

    assert_eq!(came, [Came::Held, not_built(), not_built()]);
}

/// A pass that has nothing due writes nothing for a fault to meet: the run under it is not
/// built, and says so; with no fault, the missing ending breaks it.
///
/// Scenario: the driver in memory under which nothing ever falls due; each run under each
/// condition.
///
/// Expected behavior:
/// - with no fault, the run breaks at the read after the pass, where no ending was served;
/// - under each fault, the run is not built at the courier's pass under the fault, which says
///   that the pass recorded no ending, so nothing fell due for the fault to meet.
#[test]
fn a_pass_with_nothing_due_leaves_the_run_under_a_fault_not_built_and_says_why() {
    let came = ran(Flaw::NeverDue);
    let not_built = || Came::NotBuilt {
        step: "the courier's pass under the fault",
        what:
            "the pass was answered and recorded no ending: nothing fell due for the fault to meet"
                .to_owned(),
    };

    assert_eq!(at(&came[0]), ("broke", "read after the pass"));
    assert_eq!(came[1..], [not_built(), not_built()]);
}

/// A driver that cannot make a step leaves the run not built at that step, in its words.
///
/// Scenario: the driver in memory that answers the courier's pass not built; each run under
/// each condition.
///
/// Expected behavior:
/// - each run is not built at the journey's first pass, the one before the deadline, in the
///   driver's words.
#[test]
fn a_step_the_driver_cannot_make_leaves_the_run_not_built_in_its_words() {
    let not_built = || Came::NotBuilt {
        step: "the courier's pass before the deadline",
        what: "the courier".to_owned(),
    };

    assert_eq!(
        ran(Flaw::NoCourier),
        [not_built(), not_built(), not_built()]
    );
}

/// A courier that ends a task before its deadline breaks the journey at the read after its pass
/// before the deadline.
///
/// Scenario: the driver in memory whose courier ends every open task at any pass, whatever its
/// deadline; each run under each condition.
///
/// Expected behavior:
/// - each run breaks at the read after the pass before the deadline, where the sender was served
///   `expired` and nothing was due.
#[test]
fn a_courier_that_ends_a_task_early_breaks_the_journey_at_the_pass_before_the_deadline() {
    let came = ran(Flaw::ExpiresEarly);

    assert_eq!(
        came,
        [0, 1, 2].map(|_| Came::Broke {
            step: "read after the pass before the deadline",
            what: "the sender was served [Expired] where [] was due".to_owned(),
        })
    );
}

/// A driver that reads an ended task as one that waits breaks the journey at its last read.
///
/// Scenario: the driver in memory that reads every task it holds as one that waits, ended or
/// not; each run under each condition.
///
/// Expected behavior:
/// - each run breaks at the read of whether the ended task waits.
#[test]
fn an_ended_task_read_as_waiting_breaks_the_journey_at_its_last_read() {
    assert_eq!(
        ran(Flaw::EverythingWaits).each_ref().map(at),
        [("broke", "read whether the ended task waits"); 3]
    );
}
