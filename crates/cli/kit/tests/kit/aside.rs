// SPDX-License-Identifier: Apache-2.0
//! The journey `a-task-set-aside` through the driver in memory: it holds where the driver does what
//! the kit expects, comes to what each flaw makes of it, and is the one journey that a flaw at the
//! line of showings breaks.

use munus_kit::journey::{JOURNEYS, Journey, Under};
use munus_kit::{Fault, Invariant};

use crate::ideal::{Flaw, journey, ran};

/// The journey.
fn aside() -> &'static Journey {
    journey("a-task-set-aside")
}

/// The flaws that only a task at its line of showings meets.
const AT_THE_LINE: [Flaw; 6] = [
    Flaw::PullStopsWholeAtTheLine,
    Flaw::ShownAFourthTime,
    Flaw::SenderNotTold,
    Flaw::OwnerNotTold,
    Flaw::AgentToldToo,
    Flaw::ForgetsWhatItSetsAside,
];

/// The journey holds three invariants, and runs under nothing and each fault.
///
/// Scenario: the journey as the kit lists it.
///
/// Expected behavior:
/// - it holds `shown-before-done`, `nothing-lost` and `endings-reach-the-sender`;
/// - it runs under nothing, under the answer lost and under the write failed, in that order.
#[test]
fn the_aside_journey_holds_three_invariants_under_nothing_and_each_fault() {
    assert_eq!(
        aside().holds,
        [
            Invariant::ShownBeforeDone,
            Invariant::NothingLost,
            Invariant::EndingsReachTheSender,
        ]
    );
    assert_eq!(
        aside().under,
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
/// fault armed for the fourth session's pull.
///
/// Expected behavior:
/// - each run holds.
#[test]
fn the_aside_journey_holds_through_a_driver_that_does_what_the_kit_expects() {
    assert_eq!(ran(aside(), Flaw::None), [("held", ""); 3]);
}

/// A pull that stops whole at the line of showings leaves each run not built at the fourth
/// session's pull.
///
/// Scenario: the driver in memory whose pull, where it names a task three turns in a row showed
/// and ended unfinished, stops whole as not built, fetching nothing and keeping no turn; the
/// journey run under each condition.
///
/// Expected behavior:
/// - with no fault, the run is not built at the fourth session's pull;
/// - under each fault, it is not built at that pull under the fault, which met no fault.
#[test]
fn a_pull_that_stops_whole_at_the_line_leaves_the_journey_not_built_at_the_fourth_pull() {
    assert_eq!(
        ran(aside(), Flaw::PullStopsWholeAtTheLine),
        [
            ("not built", "the fourth session's pull"),
            ("not built", "the fourth session's pull under the fault"),
            ("not built", "the fourth session's pull under the fault")
        ]
    );
}

/// A task shown a fourth time breaks each run at the first pull that shows it.
///
/// Scenario: the driver in memory that keeps no line of showings, so a task is never set aside;
/// the journey run under each condition.
///
/// Expected behavior:
/// - with no fault, the run breaks at the fourth session's pull, which shows both tasks where the
///   second alone was due;
/// - with that pull's answer lost, it breaks at the next pull, which shows both where `not_held`
///   was due;
/// - with that pull's write failed, it breaks at the pull made again, which shows both.
#[test]
fn a_task_shown_a_fourth_time_breaks_the_journey_at_the_first_pull_that_shows_it() {
    assert_eq!(
        ran(aside(), Flaw::ShownAFourthTime),
        [
            ("broke", "the fourth session's pull"),
            ("broke", "the next pull, naming both"),
            ("broke", "the fourth session's pull made again")
        ]
    );
}

/// A sender not told that its task was set aside breaks each run at the read of what it was told.
///
/// Scenario: the driver in memory that, setting a task aside, tells the owner alone; the journey
/// run under each condition.
///
/// Expected behavior:
/// - each run breaks at the read of what the sender was told, which is nothing where one word was
///   due.
#[test]
fn a_sender_not_told_breaks_the_journey_at_what_the_sender_was_told() {
    assert_eq!(
        ran(aside(), Flaw::SenderNotTold),
        [("broke", "read what the sender was told"); 3]
    );
}

/// An owner not told, or an agent told too, breaks each run at the read of what each was told.
///
/// Scenario: the driver in memory that, setting a task aside, tells its sender alone; then the
/// one that tells its agent too; the journey run under each condition.
///
/// Expected behavior:
/// - with the owner not told, each run breaks at the read of what the owner was told;
/// - with the agent told, each run breaks at the read of what the agent was told.
#[test]
fn an_owner_not_told_or_an_agent_told_breaks_the_journey_at_what_each_was_told() {
    assert_eq!(
        ran(aside(), Flaw::OwnerNotTold),
        [("broke", "read what the owner was told"); 3]
    );
    assert_eq!(
        ran(aside(), Flaw::AgentToldToo),
        [("broke", "read what the agent was told"); 3]
    );
}

/// A task forgotten when it is set aside breaks each run at the read of whether it waits.
///
/// Scenario: the driver in memory that, setting a task aside, tells its sender and the owner and
/// then forgets the task; the journey run under each condition.
///
/// Expected behavior:
/// - each run breaks at the read of whether the first waits: it waits nowhere, though it never
///   ended.
#[test]
fn a_task_forgotten_when_set_aside_breaks_the_journey_at_whether_it_waits() {
    assert_eq!(
        ran(aside(), Flaw::ForgetsWhatItSetsAside),
        [("broke", "read whether the first waits"); 3]
    );
}

/// What fails only at the line of showings breaks only the journeys that reach the line; what fails
/// at any task set aside, those that set one aside at either line; and what fails only at the
/// owner's words, this one alone.
///
/// Scenario: every journey the kit lists, each under each thing it runs under, through the driver
/// in memory with each flaw that only a task at a line meets: a pull that stops whole at the line
/// of showings; a task shown a fourth time; a sender not told; an owner not told; an agent told; a
/// task forgotten once set aside.
///
/// Expected behavior:
/// - with the pull that stops whole, and with the task shown a fourth time, the journeys with a
///   run that does not hold are the four whose tasks reach the line of showings: this one,
///   `two-tasks-set-aside-in-one-pull`, `a-pull-whose-tasks-are-all-set-aside` and
///   `a-turn-that-pulled-earlier-finished-later`;
/// - with the sender not told, the agent told, and the task forgotten, they are those four and
///   `a-task-released-twelve-times`, whose task is set aside at the line of releases;
/// - with the owner not told, they are this one alone, the one journey that reads the owner's
///   words.
#[test]
fn what_fails_only_at_the_line_of_showings_breaks_only_the_journeys_that_reach_the_line() {
    let reach: &[&str] = &[
        "a-task-set-aside",
        "two-tasks-set-aside-in-one-pull",
        "a-pull-whose-tasks-are-all-set-aside",
        "a-task-released-twelve-times",
        "a-turn-that-pulled-earlier-finished-later",
    ];
    let showings: Vec<&str> = (reach.iter().copied())
        .filter(|word| *word != "a-task-released-twelve-times")
        .collect();
    for flaw in AT_THE_LINE {
        let breaks: Vec<&str> = JOURNEYS
            .iter()
            .filter(|journey| ran(journey, flaw).iter().any(|(came, _)| *came != "held"))
            .map(|journey| journey.word)
            .collect();
        let due = if flaw == Flaw::OwnerNotTold {
            &reach[..1]
        } else if [Flaw::PullStopsWholeAtTheLine, Flaw::ShownAFourthTime].contains(&flaw) {
            &showings[..]
        } else {
            reach
        };
        assert_eq!(breaks, due, "{flaw:?}");
    }
}

/// A driver that reads the owner's words at a sender's address, and that sender's at the owner's,
/// breaks the journey where the second sender is read: one aside of the first was due to the owner
/// and none to the second sender, and the two counts differ.
///
/// Scenario: the driver in memory that reads the owner's words at the address of the agent that
/// sent last, the second sender, and that sender's at the owner's; the journey run under each
/// condition.
///
/// Expected behavior:
/// - each run breaks at the read of what the second sender was told, one word where none was due.
#[test]
fn reading_the_owner_s_words_at_a_sender_s_address_breaks_the_journey_at_the_second_sender() {
    assert_eq!(
        ran(aside(), Flaw::OwnerReadAtTheLastSender),
        [("broke", "read what the second sender was told"); 3]
    );
}

/// A session that loses what the one before had in hand, or a turn that outlives its session,
/// breaks the journey before the line is met.
///
/// Scenario: the driver in memory that forgets, when a session starts where another was, each
/// task that one had taken; then the one that takes each session's turn for the first session's
/// of the same name, so the turns the sessions die in are one, which never ends unfinished; the
/// journey run under each condition.
///
/// Expected behavior:
/// - with the start that loses what was in hand, each run breaks at the second session's pull,
///   refused where the first was due;
/// - with the turn that outlives its session, the first is never set aside: the run breaks at the
///   fourth session's pull with no fault, at the next pull where that pull's answer was lost, and
///   at the pull made again where its write failed.
#[test]
fn a_start_that_loses_what_was_in_hand_or_one_turn_for_all_breaks_the_journey_before_the_line() {
    assert_eq!(
        ran(aside(), Flaw::StartLosesWhatWasInHand),
        [("broke", "the second session's pull"); 3]
    );
    assert_eq!(
        ran(aside(), Flaw::TurnsOutliveTheirSession),
        [
            ("broke", "the fourth session's pull"),
            ("broke", "the next pull, naming both"),
            ("broke", "the fourth session's pull made again")
        ]
    );
}

/// A pull made again that fetches its tasks again breaks each run at the pull that recovers the
/// second.
///
/// Scenario: the driver in memory whose pull, made again in its turn, fetches again a task the
/// turn fetched; the journey run under each condition.
///
/// Expected behavior:
/// - each run breaks at the second pulled alone, which shows it twice where once was due.
#[test]
fn a_pull_made_again_that_fetches_twice_breaks_the_journey_at_the_second_pulled_alone() {
    assert_eq!(
        ran(aside(), Flaw::PullCountedTwice),
        [("broke", "the second pulled alone"); 3]
    );
}

/// A fault the driver accepts and never injects leaves each faulted run not built.
///
/// Scenario: the driver in memory that accepts a fault and never injects it; the journey run under
/// each condition.
///
/// Expected behavior:
/// - with no fault, the run holds;
/// - under each fault, the fourth session's pull is answered, and the run is not built at that pull
///   under the fault.
#[test]
fn a_fault_never_injected_leaves_the_aside_journey_s_faulted_runs_not_built() {
    assert_eq!(
        ran(aside(), Flaw::DropsTheFault),
        [
            ("held", ""),
            ("not built", "the fourth session's pull under the fault"),
            ("not built", "the fourth session's pull under the fault")
        ]
    );
}
