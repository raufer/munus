// SPDX-License-Identifier: Apache-2.0
//! The journey `a-question-shown-and-answered` through the driver in memory: it holds where the
//! driver does what the kit expects, and comes to what each flaw makes of it.

use munus_kit::journey::{Journey, Under};
use munus_kit::{Fault, Invariant};

use crate::ideal::{Flaw, journey, ran};

/// The journey.
fn question() -> &'static Journey {
    journey("a-question-shown-and-answered")
}

/// The journey holds four invariants, and runs under nothing and each fault.
///
/// Scenario: the journey as the kit lists it.
///
/// Expected behavior:
/// - it holds `shown-before-done`, `endings-reach-the-sender`, `nothing-lost` and
///   `one-act-per-id`;
/// - it runs under nothing, under the answer lost and under the write failed, in that order.
#[test]
fn the_question_journey_holds_four_invariants_under_nothing_and_each_fault() {
    assert_eq!(
        question().holds,
        [
            Invariant::ShownBeforeDone,
            Invariant::EndingsReachTheSender,
            Invariant::NothingLost,
            Invariant::OneActPerId,
        ]
    );
    assert_eq!(
        question().under,
        [
            Under::Nothing,
            Under::Fault(Fault::LoseTheNextAnswer),
            Under::Fault(Fault::FailTheNextCommit),
        ]
    );
}

/// Through a driver that does what the kit expects, the journey holds under each condition.
///
/// Scenario: the driver in memory with no flaw; the journey run under nothing, and under each
/// fault armed for the pull's keep and again for the answer's write.
///
/// Expected behavior:
/// - each run holds.
#[test]
fn the_question_journey_holds_through_a_driver_that_does_what_the_kit_expects() {
    assert_eq!(ran(question(), Flaw::None), [("held", ""); 3]);
}

/// A pull that ends the task it shows breaks the journey before the answer.
///
/// Scenario: the driver in memory whose pull ends each task it fetches, completed; the journey
/// run under each condition.
///
/// Expected behavior:
/// - with no fault, and with the pull's write failed, the run breaks at the sender's read while
///   the task is shown, which is served an ending where none was due;
/// - with the pull's answer lost, its keep landed and ended the task, so the pull made again is
///   refused, and the run breaks there.
#[test]
fn a_pull_that_ends_the_task_breaks_the_journey_before_the_answer() {
    assert_eq!(
        ran(question(), Flaw::ShownIsDone),
        [
            ("broke", "read while shown"),
            ("broke", "pull again"),
            ("broke", "read while shown")
        ]
    );
}

/// A pull made again that fetches the task again breaks the run whose lost keep is made again.
///
/// Scenario: the driver in memory whose pull, made again in its turn, fetches again a task the
/// turn fetched; the journey run under each condition.
///
/// Expected behavior:
/// - with no fault, the one pull fetches the task once, and the run holds;
/// - with the pull's answer lost, its keep landed, and the pull made again breaks: the turn has
///   fetched the task twice;
/// - with the pull's write failed, nothing was kept, the pull made again fetches it once, and the
///   run holds.
#[test]
fn a_pull_made_again_that_fetches_twice_breaks_the_run_with_the_lost_keep() {
    assert_eq!(
        ran(question(), Flaw::PullCountedTwice),
        [("held", ""), ("broke", "pull again"), ("held", "")]
    );
}

/// A pull answered from what it names never meets the fault, so a faulted run is not built.
///
/// Scenario: the driver in memory that answers a pull with the tasks it names, whatever its turn
/// holds; the journey run under each condition.
///
/// Expected behavior:
/// - with no fault, the run holds, as the answer and the turn agree;
/// - under each fault, the pull is answered, and the run is not built at the pull under the
///   fault.
#[test]
fn a_pull_answered_from_what_it_names_never_meets_the_fault() {
    assert_eq!(
        ran(question(), Flaw::PullFromMemory),
        [
            ("held", ""),
            ("not built", "pull under the fault"),
            ("not built", "pull under the fault")
        ]
    );
}

/// An answer made again under its id and taken for a new act breaks the run whose answer was
/// lost after its write.
///
/// Scenario: the driver in memory that takes an answer made again under its id for a new act,
/// which it refuses on a task that has ended; the journey run under each condition.
///
/// Expected behavior:
/// - with no fault, the answer is made once, and the run holds;
/// - with the answer's answer lost, the answer landed and the task ended, and the answer made
///   again is refused: the run breaks there;
/// - with the answer's write failed, nothing landed, the answer made again lands, and the run
///   holds.
#[test]
fn an_answer_made_again_taken_for_a_new_act_breaks_the_run_with_the_lost_answer() {
    assert_eq!(
        ran(question(), Flaw::AnswerRetriedAsNew),
        [("held", ""), ("broke", "answer again"), ("held", "")]
    );
}

/// An ending answered from the deadline breaks the journey at the first read that shows it.
///
/// Scenario: the driver in memory that answers an ending from the deadline it was told, not
/// from what has ended; the journey run under each condition, all before the deadline.
///
/// Expected behavior:
/// - with no fault, and with the answer's write failed, the run breaks at the read after the
///   answer, which is served nothing where the completed ending was due;
/// - with the answer's answer lost, it breaks at the read in between, before the answer is made
///   again.
#[test]
fn an_ending_answered_from_the_deadline_breaks_the_journey() {
    assert_eq!(
        ran(question(), Flaw::Remembers),
        [
            ("broke", "read after the answer"),
            ("broke", "read after the answer under the fault"),
            ("broke", "read after the answer")
        ]
    );
}

/// A fault the driver accepts and never injects leaves each faulted run not built.
///
/// Scenario: the driver in memory that accepts a fault and never injects it; the journey run
/// under each condition.
///
/// Expected behavior:
/// - with no fault, the run holds;
/// - under each fault, the pull is answered, and the run is not built at the pull under the
///   fault.
#[test]
fn a_fault_never_injected_leaves_the_faulted_runs_not_built() {
    assert_eq!(
        ran(question(), Flaw::DropsTheFault),
        [
            ("held", ""),
            ("not built", "pull under the fault"),
            ("not built", "pull under the fault")
        ]
    );
}
