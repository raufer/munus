// SPDX-License-Identifier: Apache-2.0
//! The journey `an-echo-loop-cut-off` through the driver in memory: it holds where the driver
//! stands the limit for a pair and names it, and breaks where it stands none or names another.

use munus_kit::Invariant;
use munus_kit::journey::{Came, JOURNEYS, Journey, Under};

use crate::ideal::{Flaw, Ideal};

/// The journey.
fn journey() -> &'static Journey {
    JOURNEYS
        .iter()
        .find(|journey| journey.word == "an-echo-loop-cut-off")
        .unwrap()
}

/// What the journey came to through the driver that fails as `flaw` names.
fn ran(flaw: Flaw) -> Came {
    (journey().run)(&mut Ideal::with(flaw), Under::Nothing)
}

/// The journey holds `loops-are-cut-off`, and runs under nothing.
///
/// Scenario: the journey as the kit lists it.
///
/// Expected behavior:
/// - it holds `loops-are-cut-off` alone, and runs under nothing.
#[test]
fn the_echo_loop_holds_loops_are_cut_off_and_runs_under_nothing() {
    assert_eq!(journey().holds, [Invariant::LoopsAreCutOff]);
    assert_eq!(journey().under, [Under::Nothing]);
}

/// Through a driver that stands the limit for a pair and names it, the loop is cut off and the
/// journey holds.
///
/// Scenario: the driver in memory with no flaw, which refuses the twenty-first exchange between
/// two agents by the limit for a pair.
///
/// Expected behavior:
/// - the run holds.
#[test]
fn the_echo_loop_holds_through_a_driver_that_stands_the_limit_for_a_pair() {
    assert_eq!(ran(Flaw::None), Came::Held);
}

/// A refusal that names another line breaks the journey at the first reply past the line.
///
/// Scenario: the driver in memory that refuses the twenty-first exchange, naming `rate`.
///
/// Expected behavior:
/// - the run breaks at the reply past the line: a refusal by `rate` came where a refusal of
///   message 21 by `limit for a pair` was due.
#[test]
fn a_refusal_that_names_another_line_breaks_the_echo_loop() {
    let Came::Broke { step, what } = ran(Flaw::MisnamesTheLine) else {
        panic!("not broken");
    };

    assert_eq!(step, "a reply past the line");
    assert!(what.starts_with("Refused("), "{what}");
    assert!(what.contains("Some(\"rate\")"), "{what}");
    assert!(
        what.ends_with("came where a refusal of message 21 by `limit for a pair` was due"),
        "{what}"
    );
}

/// A loop that no line cuts off breaks the journey at the first reply past the line.
///
/// Scenario: the driver in memory that stands no limit for a pair.
///
/// Expected behavior:
/// - the run breaks at the reply past the line: message 21 was done where its refusal was due.
#[test]
fn a_loop_no_line_cuts_off_breaks_the_echo_loop() {
    let Came::Broke { step, what } = ran(Flaw::NoLine) else {
        panic!("not broken");
    };

    assert_eq!(step, "a reply past the line");
    assert!(what.starts_with("Done("), "{what}");
    assert!(
        what.ends_with("where a refusal of message 21 by `limit for a pair` was due"),
        "{what}"
    );
}

/// A line that refuses one side only breaks the journey at the other side's reply past it.
///
/// Scenario: the driver in memory whose limit for a pair refuses only the agent registered
/// first.
///
/// Expected behavior:
/// - the run breaks at the reply past the line: message 22, the second agent's, was done where
///   its refusal was due.
#[test]
fn a_line_that_refuses_one_side_only_breaks_the_echo_loop() {
    let Came::Broke { step, what } = ran(Flaw::OneSideOnly) else {
        panic!("not broken");
    };

    assert_eq!(step, "a reply past the line");
    assert!(what.starts_with("Done("), "{what}");
    assert!(
        what.ends_with("where a refusal of message 22 by `limit for a pair` was due"),
        "{what}"
    );
}

/// A new send merged into an open task breaks the journey too, at the first reply past the line:
/// the driver's limit for a pair counts tasks, and a merged send opens none.
///
/// Scenario: the driver in memory that answers a new send to a recipient holding an open task of
/// the same sender with that task, opening none; the retry journeys hold its own test.
///
/// Expected behavior:
/// - the run breaks at the reply past the line: message 21 was done, naming the first task, where
///   its refusal was due.
#[test]
fn a_new_send_merged_into_an_open_task_breaks_the_echo_loop_too() {
    let Came::Broke { step, what } = ran(Flaw::MergesSends) else {
        panic!("not broken");
    };

    assert_eq!(step, "a reply past the line");
    assert!(
        what.starts_with("Done(Sent { task: Task(\"task-1\") })"),
        "{what}"
    );
    assert!(
        what.ends_with("where a refusal of message 21 by `limit for a pair` was due"),
        "{what}"
    );
}
