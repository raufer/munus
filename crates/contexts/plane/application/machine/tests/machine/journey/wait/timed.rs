// SPDX-License-Identifier: Apache-2.0
//! When a wait runs out, by the store's time in whole seconds: once that time is past its length
//! after the second it began in, never at its length, which on the system's clock may be less than
//! its length after it began; when the follower already waits for a later time, at its own
//! deadline, not at the follower's next interval; and a wait of no length at its first look.

use std::pin::pin;

use kernel::saying::task::Position;
use kernel::shape::ledger::Time;
use munus_machine::follow;

use super::{Told, follows, held, message, once, poll, reading, sent, task_1, told};
use crate::space::principal;

/// A wait held while the follower waits for a later time runs out the second past its length,
/// woken by the follower then, not at the follower's next interval, and not at its length.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`; the follower runs, and waits at 0 for its
/// interval of 10; then `ana` waits two seconds on `message-1`; the clock moves to 2, then to 3,
/// the follower polled after each.
///
/// Expected behavior:
/// - the wait is held at 2, two seconds after the second it began in began;
/// - at 3 it answers "not ended", with `task-1` waiting;
/// - the follower woke at the time it waited for once, at 3, not at its interval.
#[test]
fn a_wait_held_while_the_follower_waits_runs_out_the_second_past_its_length() {
    let (world, machine, bells) = sent("runs out", None);
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let ana = principal("ana");
    let read = reading("ana", message());
    let mut wait = pin!(machine.wait(&ana, &read, Some(Time(2))));
    held(wait.as_mut());

    world.at(2);
    follows(follower.as_mut());
    let at_its_length = told(poll(wait.as_mut()));
    world.at(3);
    follows(follower.as_mut());
    let past_it = told(poll(wait.as_mut()));

    assert_eq!(at_its_length, Told::Held);
    assert_eq!(
        past_it,
        Told::NotEnded(vec![task_1(Position::Waiting, None)])
    );
    assert_eq!(bells.reached(), 1);
}

/// A wait of no length is a read: it is answered "not ended" at its first look, with what its
/// waiter sees, and nothing holds it.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`; no follower runs; `ana` waits on `message-1`
/// for 0 seconds, polled once, the clock standing at 0.
///
/// Expected behavior:
/// - it answers "not ended" at that poll, with `task-1` waiting.
#[test]
fn a_wait_of_no_length_is_answered_at_its_first_look() {
    let (_world, machine, _bells) = sent("no length", None);

    let waited = told(once(machine.wait(
        &principal("ana"),
        &reading("ana", message()),
        Some(Time(0)),
    )));

    assert_eq!(
        waited,
        Told::NotEnded(vec![task_1(Position::Waiting, None)])
    );
}
