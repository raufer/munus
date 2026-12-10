// SPDX-License-Identifier: Apache-2.0
//! The journeys of a retry under an id, through the driver in memory: they hold where the driver
//! does what the kit expects, and come to what each flaw makes of them.

use munus_kit::journey::{ANSWERED_OVER, Came, JOURNEYS, Journey, Under};
use munus_kit::{Fault, Invariant};

use crate::ideal::{Flaw, Ideal};

/// The journey named `word`.
fn journey(word: &str) -> &'static Journey {
    JOURNEYS
        .iter()
        .find(|journey| journey.word == word)
        .unwrap()
}

/// The journey through one implementation.
fn lost() -> &'static Journey {
    journey("retry-after-a-lost-answer")
}

/// The journey through an implementation started again.
fn restarted() -> &'static Journey {
    journey("retry-after-a-restart")
}

/// What each run of `journey`, under each thing it runs under, came to through the driver that
/// fails as `flaw` names: the kind, and the step where it did not hold.
fn ran(journey: &Journey, flaw: Flaw) -> Vec<(&'static str, &'static str)> {
    journey
        .under
        .iter()
        .map(
            |under| match (journey.run)(&mut Ideal::with(flaw), *under) {
                Came::Held => ("held", ""),
                Came::Broke { step, .. } => ("broke", step),
                Came::NotBuilt { step, .. } => ("not built", step),
            },
        )
        .collect()
}

/// The two journeys hold `one-act-per-id` and `nothing-lost`, and run under what each says.
///
/// Scenario: the two journeys as the kit lists them.
///
/// Expected behavior:
/// - the journey through one implementation holds `one-act-per-id` and `nothing-lost`, and runs
///   under nothing, the answer lost and the write failed;
/// - the journey through one started again holds the same two, and runs under the answer lost
///   and the write failed.
#[test]
fn the_retry_journeys_hold_one_act_per_id_and_nothing_lost() {
    let faults = [
        Under::Fault(Fault::LoseTheNextAnswer),
        Under::Fault(Fault::FailTheNextCommit),
    ];

    assert_eq!(
        lost().holds,
        [Invariant::OneActPerId, Invariant::NothingLost]
    );
    assert_eq!(lost().under, [&[Under::Nothing][..], &faults].concat());
    assert_eq!(
        restarted().holds,
        [Invariant::NothingLost, Invariant::OneActPerId]
    );
    assert_eq!(restarted().under, faults);
}

/// Through a driver that does what the kit expects, both journeys hold under each condition.
///
/// Scenario: the driver in memory with no flaw; each journey run under each thing it runs under.
///
/// Expected behavior:
/// - each run holds.
#[test]
fn the_retry_journeys_hold_through_a_driver_that_does_what_the_kit_expects() {
    assert_eq!(ran(lost(), Flaw::None), [("held", ""); 3]);
    assert_eq!(ran(restarted(), Flaw::None), [("held", ""); 2]);
}

/// A retry taken for a new act breaks both journeys at the first retry that names another task.
///
/// Scenario: the driver in memory that takes a retry under an id for a new act; each journey run
/// under each thing it runs under.
///
/// Expected behavior:
/// - with no fault, the journey through one implementation breaks at the retry, which names
///   another task than the send did;
/// - under each fault, each journey breaks at the second retry, which names another task than
///   the first.
#[test]
fn a_retry_taken_for_a_new_act_breaks_both_journeys() {
    assert_eq!(
        ran(lost(), Flaw::RetriesAsNew),
        [
            ("broke", "retry"),
            ("broke", "retry again"),
            ("broke", "retry again")
        ]
    );
    assert_eq!(
        ran(restarted(), Flaw::RetriesAsNew),
        [("broke", "retry again"); 2]
    );
}

/// The id sent again with other content and answered as a retry breaks the journey.
///
/// Scenario: the driver in memory that answers an id sent again with other content as a retry;
/// the journey through one implementation under each condition.
///
/// Expected behavior:
/// - each run breaks at the send of the id with other content, where `id_conflict` was due.
#[test]
fn the_id_with_other_content_answered_as_a_retry_breaks_the_journey() {
    assert_eq!(
        ran(lost(), Flaw::NoIdConflict),
        [("broke", "the id with other content"); 3]
    );
}

/// A restart that forgets the ids it held breaks the retry after it, where the lost send had
/// landed.
///
/// Scenario: the driver in memory that forgets, when started again, the ids of the acts it
/// holds; the journey through an implementation started again, under each fault.
///
/// Expected behavior:
/// - where the answer was lost after the write, the run breaks at the read after the retries:
///   two tasks wait where one was due;
/// - where the write failed, nothing had landed to forget, and the run holds.
#[test]
fn a_restart_that_forgets_the_ids_breaks_the_retry_after_it() {
    assert_eq!(
        ran(restarted(), Flaw::ForgetsOnRestart),
        [("broke", "read after the retries"), ("held", "")]
    );
}

/// A driver that cannot restart leaves the journey through a restart not built at the restart.
///
/// Scenario: the driver in memory that cannot be started again; the journey through an
/// implementation started again, under each fault.
///
/// Expected behavior:
/// - each run is not built at the restart.
#[test]
fn a_driver_that_cannot_restart_leaves_the_journey_not_built_at_the_restart() {
    assert_eq!(
        ran(restarted(), Flaw::NoRestart),
        [("not built", "restart"); 2]
    );
}

/// A fault armed that never falls leaves each retry journey under it not built at the send, and
/// says that the write was answered.
///
/// Scenario: the driver in memory that accepts a fault and never injects it; each journey run
/// under each thing it runs under.
///
/// Expected behavior:
/// - with no fault, the journey through one implementation holds;
/// - under each fault, each run is not built at the send under the fault, which says that the
///   write was answered: the fault never fell on it, or the implementation answered over it.
#[test]
fn a_fault_that_never_falls_leaves_each_retry_journey_not_built_at_the_send() {
    let not_built = || Came::NotBuilt {
        step: "send under the fault",
        what: ANSWERED_OVER.to_owned(),
    };

    assert_eq!(
        ran(lost(), Flaw::DropsTheFault),
        [
            ("held", ""),
            ("not built", "send under the fault"),
            ("not built", "send under the fault")
        ]
    );
    assert_eq!(
        (restarted().run)(
            &mut Ideal::with(Flaw::DropsTheFault),
            Under::Fault(Fault::LoseTheNextAnswer)
        ),
        not_built()
    );
}
