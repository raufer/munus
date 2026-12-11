// SPDX-License-Identifier: Apache-2.0
//! The journeys of a retry under an id, through the driver in memory: they hold where the driver
//! does what the kit expects, and come to what each flaw makes of them.

use munus_kit::journey::{ANSWERED_OVER, Came, Journey, Under};
use munus_kit::{Fault, Invariant};

use crate::ideal::{Flaw, Ideal, journey, ran};

/// The journey through one implementation.
fn lost() -> &'static Journey {
    journey("retry-after-a-lost-answer")
}

/// The journey through an implementation started again.
fn restarted() -> &'static Journey {
    journey("retry-after-a-restart")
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

/// A driver that answers how many tasks wait from the sends it answered breaks each journey
/// where the answer was lost after the write, at the read after the send.
///
/// Scenario: the driver in memory whose `waiting` counts the tasks of the sends it answered, not
/// what it holds; each journey run under each thing it runs under.
///
/// Expected behavior:
/// - where the answer was lost after the write, each journey breaks at the read after the send:
///   the driver was answered with no task, and one waits;
/// - with no fault and where the write failed, what it was told is what it holds, and the runs
///   hold.
#[test]
fn a_count_of_what_waits_from_memory_breaks_each_journey_after_a_lost_answer() {
    assert_eq!(
        ran(lost(), Flaw::WaitingFromMemory),
        [("held", ""), ("broke", "read after the send"), ("held", "")]
    );
    assert_eq!(
        ran(restarted(), Flaw::WaitingFromMemory),
        [("broke", "read after the send"), ("held", "")]
    );
}

/// A driver that answers a send under an id it answered before from that answer breaks the
/// journey at the id with other content.
///
/// Scenario: the driver in memory that answers a send under an id it answered before from that
/// answer, whatever it holds; each journey run under each thing it runs under.
///
/// Expected behavior:
/// - each run of the journey through one implementation breaks at the id with other content,
///   which the driver answers with the first task where `id_conflict` was due;
/// - the journey through a restart, which sends no other content under the id, holds.
#[test]
fn a_retry_answered_from_memory_breaks_the_journey_at_the_id_with_other_content() {
    assert_eq!(
        ran(lost(), Flaw::RetryFromMemory),
        [("broke", "the id with other content"); 3]
    );
    assert_eq!(ran(restarted(), Flaw::RetryFromMemory), [("held", ""); 2]);
}

/// A retry answered as recorded that also opens a second task breaks each journey at the read
/// after the retries.
///
/// Scenario: the driver in memory that answers a retry with the act as recorded and also opens a
/// second task; each journey run under each thing it runs under.
///
/// Expected behavior:
/// - each run breaks at the read after the retries, where more than one task waits.
#[test]
fn a_hidden_second_task_breaks_each_journey_at_the_read_after_the_retries() {
    assert_eq!(
        ran(lost(), Flaw::HiddenSecondTask),
        [("broke", "read after the retries"); 3]
    );
    assert_eq!(
        ran(restarted(), Flaw::HiddenSecondTask),
        [("broke", "read after the retries"); 2]
    );
}

/// A restart that starts the count of made task ids again breaks the journey through it at the
/// read of the earlier send, whichever write was lost.
///
/// Scenario: the driver in memory that, started again, counts its task ids from nothing, so that
/// the next task it makes takes the place of the earlier send's; the journey through a restart,
/// under each fault.
///
/// Expected behavior:
/// - each run breaks at the read of the earlier send's recipient, where its task no longer waits.
#[test]
fn a_restart_that_resets_the_count_of_made_ids_breaks_the_journey_whichever_write_was_lost() {
    assert_eq!(
        ran(restarted(), Flaw::ResetsCountsOnRestart),
        [("broke", "read the earlier send's recipient"); 2]
    );
}

/// The id with other content refused under another code than `id_conflict` breaks the journey.
///
/// Scenario: the driver in memory that refuses an id sent again with other content as a repeat;
/// the journey through one implementation, under each condition.
///
/// Expected behavior:
/// - each run breaks at the id with other content, where `id_conflict` was due.
#[test]
fn the_id_with_other_content_refused_as_a_repeat_breaks_the_journey() {
    assert_eq!(
        ran(lost(), Flaw::RefusesAsRepeat),
        [("broke", "the id with other content"); 3]
    );
}

/// A new send merged into an open task of the same sender breaks each journey at the read after
/// the send under a new id.
///
/// Scenario: the driver in memory that answers a new send to a recipient holding an open task of
/// the same sender with that task, opening none; each journey run under each thing it runs
/// under.
///
/// Expected behavior:
/// - each run breaks at the read after the send under a new id, where one task waits where two
///   were due.
#[test]
fn a_new_send_merged_into_an_open_task_breaks_each_journey_after_the_send_under_a_new_id() {
    assert_eq!(
        ran(lost(), Flaw::MergesSends),
        [("broke", "read after a send under a new id"); 3]
    );
    assert_eq!(
        ran(restarted(), Flaw::MergesSends),
        [("broke", "read after a send under a new id"); 2]
    );
}

/// A retry answered with the message its act said, not the task it opened, breaks the journey
/// where the send's answer was lost at the read of the task the retries name.
///
/// Scenario: the driver in memory that answers a retry with the message its act said; the
/// journey through one implementation under each condition.
///
/// Expected behavior:
/// - with no fault, the run breaks at the retry, which names another than the send did;
/// - where the answer was lost, both retries name the message, and the run breaks at the read
///   of what they name, which does not wait as a task;
/// - where the write failed, the first retry lands the task, and the run breaks at the second.
#[test]
fn a_retry_that_names_the_message_breaks_the_journey_at_the_read_of_what_it_names() {
    assert_eq!(
        ran(lost(), Flaw::NamesTheMessage),
        [
            ("broke", "retry"),
            ("broke", "read the task the retries name"),
            ("broke", "retry again")
        ]
    );
}

/// A journey starts what serves its space again exactly where it says it does, so that a driver
/// can keep its store where a start again finds it for that journey alone.
///
/// Scenario: every journey written, under each thing it runs under, through the driver in memory
/// that cannot start again.
///
/// Expected behavior:
/// - each run of the journey that says it starts again comes to not built at `restart`;
/// - each run of every other journey holds.
#[test]
fn a_journey_starts_its_server_again_exactly_where_it_says_it_does() {
    let came: Vec<(&str, Under, bool, Came)> = (munus_kit::journey::JOURNEYS.iter())
        .flat_map(|journey| {
            journey.under.iter().map(move |under| {
                let mut driver = Ideal::with(Flaw::NoRestart);
                let came = (journey.run)(&mut driver, *under);
                (journey.word, *under, journey.restarts, came)
            })
        })
        .collect();

    for (word, under, restarts, came) in came {
        if restarts {
            assert!(
                matches!(
                    came,
                    Came::NotBuilt {
                        step: "restart",
                        ..
                    }
                ),
                "{word} under {under:?}: {came:?}"
            );
        } else {
            assert_eq!(came, Came::Held, "{word} under {under:?}");
        }
    }
}
