// SPDX-License-Identifier: Apache-2.0
//! What a wait holds to beside its journeys: it writes and keeps nothing; it reads again after it
//! is held, so that an ending landed in between is not missed; only the waits on a fact an entry
//! names are woken; a message with two copies has ended once each has; no wait is held past five
//! minutes; and one woken and held again is answered at its deadline.

use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};

use kernel::project::Thing;
use kernel::saying::task::Position;
use kernel::shape::ledger::{Signal, Time};
use kernel::shape::machine::Referred;
use kernel::shape::seats::Places;
use kernel::shape::task::{By, Ending};
use munus_machine::{courier, follow};
use store::{Anchor, Beside};

use super::{Told, act, by, follows, held, message, once, poll, reading, sent, task_1, told};
use crate::moving::Point;
use crate::showing::{id, landed};
use crate::space::{
    World, agent, answer, answered, declare_for, lines, made, principal, register, send, space,
    take,
};

/// A waker that counts how often it is woken.
#[derive(Default)]
struct Count(AtomicUsize);

impl Wake for Count {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// A wait writes nothing and keeps nothing: not an entry, not an id, not a value of the signal.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`, and `cy` has taken `agent/cy`; `ana` waits on
/// `message-1` until its deadline passes, at 60, the follower running; `cy` waits on `task-1`;
/// `ana` waits on `task-9`, which names nothing.
///
/// Expected behavior:
/// - the ledger and the anchor read as before the waits;
/// - no value of the signal `wait` is kept, for the message or the task.
#[test]
fn a_wait_writes_nothing_and_keeps_nothing() {
    let (world, machine, bells) = sent("writes nothing", None);
    landed(act(&machine, "cy", None, "cy's seat", register("cy")));
    let before = (world.ledger(), answered(world.anchor().read()));
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());

    let ana = principal("ana");
    let read = reading("ana", message());
    let mut wait = pin!(machine.wait(&ana, &read, None));
    held(wait.as_mut());
    world.at(60);
    follows(follower.as_mut());
    let at_its_deadline = told(poll(wait.as_mut()));
    let stranger = told(once(machine.wait(
        &principal("cy"),
        &reading("cy", Thing::Task(id("task-1"))),
        None,
    )));
    let unknown = told(once(machine.wait(
        &ana,
        &reading("ana", Thing::Task(id("task-9"))),
        None,
    )));
    let after = (world.ledger(), answered(world.anchor().read()));
    let kept = ["message-1", "task-1"]
        .map(|about| answered(machine.store().signal(&space(), Signal::Wait, &id(about))));

    assert_eq!(
        at_its_deadline,
        Told::NotEnded(vec![task_1(Position::Waiting, None)])
    );
    assert_eq!((stranger, unknown), (Told::Nothing, Told::Nothing));
    assert_eq!(after, before);
    assert_eq!(kept, [Ok(None), Ok(None)]);
}

/// An ending that lands after a wait's first read, before its second, is seen by the second, with
/// no nudge and no follower.
///
/// Holds `endings-reach-the-sender`.
///
/// Scenario: `bo` has taken `task-1`; `ana` waits on `task-1`, and another writer, which nudges
/// nothing, answers it right after the wait's first read, before any read of its second; the wait
/// is polled once, and no follower runs.
///
/// Expected behavior:
/// - the wait is answered at its first poll: `task-1` closed by `answer`;
/// - no nudge named the answer.
#[test]
fn an_ending_that_lands_between_a_wait_s_two_first_reads_is_seen_by_the_second() {
    let (world, machine, bells) = sent("between two reads", None);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    let nudges = bells.named().len();
    let ana = principal("ana");
    let read = reading("ana", Thing::Task(id("task-1")));
    let reads = machine.store().reads();
    answered(machine.read(&ana, &read)).unwrap();
    let one_read = machine.store().reads() - reads;
    let other = world.another();
    machine.store().arm(Point::Read(one_read), move || {
        let made = made("bo", Some(agent("bo")), "raced", answer("task-1"));
        landed(answered(other.admit(&principal("bo"), &made, b"content")));
    });

    let waited = told(once(machine.wait(&ana, &read, None)));

    assert_eq!(
        waited,
        Told::Ended(vec![task_1(
            Position::Closed,
            Some(Ending::Completed(By::Answer))
        )])
    );
    assert_eq!(bells.named().len(), nudges);
}

/// Only the waits on a fact that an entry names are woken: a step on one task wakes no wait on
/// another.
///
/// Scenario: `ana` has sent `status?` and then `ping?` to `agent/bo`, opening `task-1` and
/// `task-2`; with the follower running, `ana` waits on each task, each wait polled with a waker of
/// its own that counts; `bo` takes `task-1`; the follower is polled.
///
/// Expected behavior:
/// - the wait on `task-1` is woken once, and the wait on `task-2` never.
#[test]
fn only_the_waits_on_a_fact_an_entry_names_are_woken() {
    let (_world, machine, bells) = sent("only those named", None);
    let ping = send(agent("bo"), "ping?");
    landed(act(&machine, "ana", Some(agent("ana")), "ping?", ping));
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let ana = principal("ana");
    let (first, second) = (Arc::new(Count::default()), Arc::new(Count::default()));
    let first_read = reading("ana", Thing::Task(id("task-1")));
    let second_read = reading("ana", Thing::Task(id("task-2")));
    let mut on_first = pin!(machine.wait(&ana, &first_read, None));
    let mut on_second = pin!(machine.wait(&ana, &second_read, None));
    let held = (
        (on_first.as_mut()).poll(&mut Context::from_waker(&Waker::from(Arc::clone(&first)))),
        (on_second.as_mut()).poll(&mut Context::from_waker(&Waker::from(Arc::clone(&second)))),
    );

    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    follows(follower.as_mut());

    assert!(matches!(held, (Poll::Pending, Poll::Pending)));
    assert_eq!(
        (
            first.0.load(Ordering::SeqCst),
            second.0.load(Ordering::SeqCst)
        ),
        (1, 0)
    );
}

/// A wait on a message with two copies has ended once each copy has, and tells each.
///
/// Holds `endings-reach-the-sender`.
///
/// Scenario: the owner declares `agent` with two places a seat; `bo` and `ana` take theirs; `ana`
/// sends `status?` to `agent/bo` in two copies, with a deadline of 5, opening `task-1` and
/// `task-2` of `message-1` (§4.7); `ana` waits on `message-1`, the follower running; `bo` takes
/// and answers `task-1`; then at 5 the courier passes, and `task-2` expires.
///
/// Expected behavior:
/// - the send refers to its two copies;
/// - the wait is held once `task-1` has ended and `task-2` has not;
/// - after the expiry it ends, telling both, in the send's order: `task-1` closed by `answer`,
///   `task-2` closed `expired`.
#[test]
fn a_wait_on_a_message_with_two_copies_has_ended_once_each_copy_has() {
    let world = World::new("two copies", lines());
    let bells = super::Bells::new(world.clock());
    let machine = world.nudged(bells.clone());
    let mut declared = declare_for(None);
    if let kernel::acts::Stated::Rule(kernel::acts::rule::Rule::Role { declaration, .. }) =
        &mut declared
    {
        declaration.places = Some(Places {
            lower: 1,
            upper: Some(2),
        });
    }
    landed(act(&machine, "owner", None, "declare", declared));
    landed(act(&machine, "bo", None, "bo's seat", register("bo")));
    landed(act(&machine, "ana", None, "ana's seat", register("ana")));
    let mut twice = by(send(agent("bo"), "status?"), Some(5));
    if let kernel::acts::Stated::Send(send) = &mut twice {
        send.copies = 2;
    }
    let opened = landed(act(&machine, "ana", Some(agent("ana")), "status?", twice));
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let ana = principal("ana");
    let read = reading("ana", message());
    let mut wait = pin!(machine.wait(&ana, &read, None));
    held(wait.as_mut());

    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "answer",
        answer("task-1"),
    ));
    follows(follower.as_mut());
    let one_ended = told(poll(wait.as_mut()));
    world.at(5);
    answered(courier::pass(machine.store(), &[&machine], None, 8)).unwrap();
    follows(follower.as_mut());
    let both = told(poll(wait.as_mut()));

    assert_eq!(
        opened.receipt.map(|receipt| receipt.refers),
        Some(Referred::Several(vec![id("task-1"), id("task-2")]))
    );
    assert_eq!(one_ended, Told::Held);
    assert_eq!(
        both,
        Told::Ended(vec![
            task_1(Position::Closed, Some(Ending::Completed(By::Answer))),
            ("task-2".to_owned(), Position::Closed, Some(Ending::Expired)),
        ])
    );
}

/// A wait asked for longer than five minutes is held five minutes.
///
/// Scenario: `ana` waits on `message-1` at 0 for 600 seconds, the follower running; the clock
/// moves to 299, then to 300, the follower polled after each.
///
/// Expected behavior:
/// - the wait is held at 299, and answers "not ended" at 300, with `task-1` waiting.
#[test]
fn a_wait_asked_for_longer_than_five_minutes_is_held_five_minutes() {
    let (world, machine, bells) = sent("five minutes", None);
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let ana = principal("ana");
    let read = reading("ana", message());
    let mut wait = pin!(machine.wait(&ana, &read, Some(Time(600))));
    held(wait.as_mut());

    world.at(299);
    follows(follower.as_mut());
    let before = told(poll(wait.as_mut()));
    world.at(300);
    follows(follower.as_mut());
    let at_the_ceiling = told(poll(wait.as_mut()));

    assert_eq!(before, Told::Held);
    assert_eq!(
        at_the_ceiling,
        Told::NotEnded(vec![task_1(Position::Waiting, None)])
    );
}

/// A wait woken by an entry that names its task, and held again, is answered at its deadline, not
/// at the follower's next read after it.
///
/// Scenario: `ana` waits on `message-1` at 0, with no length stated, the follower running; at 55
/// `bo` takes `task-1`, which wakes the wait, and it is held again; the clock moves to 60, the
/// follower polled.
///
/// Expected behavior:
/// - the wait is held after the take;
/// - at 60 it answers "not ended", with `task-1` taken.
#[test]
fn a_wait_woken_and_held_again_is_answered_at_its_deadline() {
    let (world, machine, bells) = sent("woken, then its deadline", None);
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let ana = principal("ana");
    let read = reading("ana", message());
    let mut wait = pin!(machine.wait(&ana, &read, None));
    held(wait.as_mut());

    world.at(55);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    follows(follower.as_mut());
    let taken = told(poll(wait.as_mut()));
    world.at(60);
    follows(follower.as_mut());
    let at_its_deadline = told(poll(wait.as_mut()));

    assert_eq!(taken, Told::Held);
    assert_eq!(
        at_its_deadline,
        Told::NotEnded(vec![task_1(Position::Taken, None)])
    );
}
