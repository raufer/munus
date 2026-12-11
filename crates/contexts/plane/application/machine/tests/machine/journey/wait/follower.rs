// SPDX-License-Identifier: Apache-2.0
//! What the follower holds to as it reads: a deadline that comes while it reads is answered at the
//! end of that read; an ending that lands while it reads a page, or its last page, is found in that
//! read; pages shorter than it asked for, as the port allows, hide no ending; a place too old wakes
//! every wait and the follower reads on; and a wait whose store does not answer answers that
//! failure by its deadline. Each race is run by a waker the follower's own wake calls.

use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Wake, Waker};

use kernel::project::Thing;
use kernel::saying::task::Position;
use kernel::shape::task::{By, Ending};
use munus_machine::{Failed, follow};
use store::Error;

use super::{Told, act, follows, held, message, poll, reading, sent, task_1, told};
use crate::showing::{id, landed};
use crate::space::{agent, answer, answered, made, principal, register, send, take};

/// A waker that runs what it was given the first time it is woken, and counts its wakes.
struct OnWake {
    /// What runs at its first wake.
    run: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// How often it was woken.
    woken: AtomicUsize,
}

impl OnWake {
    /// A waker that runs `run` at its first wake.
    fn new(run: impl FnOnce() + Send + 'static) -> Arc<Self> {
        Arc::new(Self {
            run: Mutex::new(Some(Box::new(run))),
            woken: AtomicUsize::new(0),
        })
    }

    /// How often it was woken.
    fn woken(&self) -> usize {
        self.woken.load(Ordering::SeqCst)
    }
}

impl Wake for OnWake {
    fn wake(self: Arc<Self>) {
        self.woken.fetch_add(1, Ordering::SeqCst);
        let run = (self.run.lock().unwrap_or_else(PoisonError::into_inner)).take();
        if let Some(run) = run {
            run();
        }
    }
}

/// Polls `future` once with `waker`.
fn poll_with<F: Future>(future: std::pin::Pin<&mut F>, waker: &Arc<OnWake>) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(&Waker::from(Arc::clone(waker))))
}

/// `task-1` closed by its answer, as a wait on `message-1` tells it.
fn answered_one() -> Told {
    Told::Ended(vec![task_1(
        Position::Closed,
        Some(Ending::Completed(By::Answer)),
    )])
}

/// A deadline that comes while the follower reads is answered at the end of that read, not an
/// interval later.
///
/// Scenario: `ana` has sent `status?` and `ping?` to `agent/bo`, opening `task-1` and `task-2`;
/// she waits on `message-1` at 0 with no length stated, running out at 61, the follower running,
/// and on `task-2` with a waker that moves the store's clock to 61 when the follower wakes it; at
/// 60 `bo` takes `task-2`, and the follower reads the take, the clock passing 61 in that read.
///
/// Expected behavior:
/// - the wait on `message-1` answers "not ended" at 61, with `task-1` waiting.
#[test]
fn a_deadline_that_comes_while_the_follower_reads_is_answered_at_the_end_of_that_read() {
    let (world, machine, bells) = sent("a deadline mid-read", None);
    landed(act(
        &machine,
        "ana",
        Some(agent("ana")),
        "ping?",
        send(agent("bo"), "ping?"),
    ));
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let ana = principal("ana");
    let read = reading("ana", message());
    let mut wait = pin!(machine.wait(&ana, &read, None));
    held(wait.as_mut());
    let second = reading("ana", Thing::Task(id("task-2")));
    let mut other = pin!(machine.wait(&ana, &second, None));
    let hand = world.hand();
    let moves_the_clock = OnWake::new(move || hand(61));
    let other_held = poll_with(other.as_mut(), &moves_the_clock).is_pending();

    world.at(60);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take 2",
        take("task-2"),
    ));
    follows(follower.as_mut());
    let at_its_deadline = told(poll(wait.as_mut()));

    assert!(other_held);
    assert_eq!(
        at_its_deadline,
        Told::NotEnded(vec![task_1(Position::Waiting, None)])
    );
}

/// An ending that lands while the follower reads its first page of two is found in that read.
///
/// Holds `endings-reach-the-sender`.
///
/// Scenario: `ana` has sent `status?` and `ping?`, and `bo` has taken `task-1`; `ana` waits on
/// `message-1`, and on `task-2` with a waker that, when the follower wakes it, has another writer
/// that nudges nothing answer `task-1`; that writer then lands 71 entries, the tenth a take of
/// `task-2`; at the interval the follower reads them.
///
/// Expected behavior:
/// - the wait is held before the interval;
/// - the follower reads at least two pages, and the wait ends at the interval: `task-1` closed by
///   `answer`.
#[test]
fn an_ending_that_lands_while_the_follower_reads_a_page_is_found_in_that_read() {
    let (world, machine, bells) = sent("an ending mid-page", None);
    landed(act(
        &machine,
        "ana",
        Some(agent("ana")),
        "ping?",
        send(agent("bo"), "ping?"),
    ));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let ana = principal("ana");
    let read = reading("ana", message());
    let mut wait = pin!(machine.wait(&ana, &read, None));
    held(wait.as_mut());
    let second = reading("ana", Thing::Task(id("task-2")));
    let mut other = pin!(machine.wait(&ana, &second, None));
    let writer = world.another();
    let answers = OnWake::new(move || {
        let made = made("bo", Some(agent("bo")), "answer mid-page", answer("task-1"));
        landed(answered(writer.admit(&principal("bo"), &made, b"content")));
    });
    let other_held = poll_with(other.as_mut(), &answers).is_pending();
    let quiet = world.another();
    for one in 0..70 {
        if one == 10 {
            let made = made("bo", Some(agent("bo")), "take 2", take("task-2"));
            landed(answered(quiet.admit(&principal("bo"), &made, b"content")));
        }
        let who = format!("p{one}");
        let made = made(&who, None, &format!("{who}'s seat"), register(&who));
        landed(answered(quiet.admit(&principal(&who), &made, b"content")));
    }

    let feeds = machine.store().feeds();
    let before = told(poll(wait.as_mut()));
    world.at(follow::EVERY.0);
    follows(follower.as_mut());
    let pages = machine.store().feeds() - feeds;
    let at_the_interval = told(poll(wait.as_mut()));

    assert!(other_held);
    assert_eq!(before, Told::Held);
    assert!(pages >= 2, "the follower read {pages} pages");
    assert_eq!(at_the_interval, answered_one());
}

/// An ending that lands while the follower reads its last page is found in that read, whether its
/// writer nudges or not.
///
/// Holds `endings-reach-the-sender`.
///
/// Scenario: `ana` has sent `status?` and `ping?`, and `bo` has taken `task-1`; `ana` waits on
/// `message-1`, and on `task-2` with a waker that answers `task-1` when the follower wakes it,
/// once through a machine that nudges the seam and once through a writer that nudges nothing; at
/// 3 `bo` takes `task-2`, and the follower reads the take.
///
/// Expected behavior:
/// - each time, the wait ends in that same read, before the interval: `task-1` closed by
///   `answer`.
#[test]
fn an_ending_that_lands_while_the_follower_reads_its_last_page_is_found_in_that_read() {
    for nudging in [true, false] {
        let (world, machine, bells) = sent("an ending in the last page", None);
        landed(act(
            &machine,
            "ana",
            Some(agent("ana")),
            "ping?",
            send(agent("bo"), "ping?"),
        ));
        landed(act(
            &machine,
            "bo",
            Some(agent("bo")),
            "take",
            take("task-1"),
        ));
        let mut follower = pin!(follow::follow(&machine, &bells));
        follows(follower.as_mut());
        let ana = principal("ana");
        let read = reading("ana", message());
        let mut wait = pin!(machine.wait(&ana, &read, None));
        held(wait.as_mut());
        let second = reading("ana", Thing::Task(id("task-2")));
        let mut other = pin!(machine.wait(&ana, &second, None));
        let (nudger, writer) = (world.nudged(bells.clone()), world.another());
        let answers = OnWake::new(move || {
            let made = made(
                "bo",
                Some(agent("bo")),
                "answer last page",
                answer("task-1"),
            );
            let came = if nudging {
                answered(nudger.admit(&principal("bo"), &made, b"content"))
            } else {
                answered(writer.admit(&principal("bo"), &made, b"content"))
            };
            landed(came);
        });
        let other_held = poll_with(other.as_mut(), &answers).is_pending();

        world.at(3);
        landed(act(
            &machine,
            "bo",
            Some(agent("bo")),
            "take 2",
            take("task-2"),
        ));
        follows(follower.as_mut());
        let in_that_read = told(poll(wait.as_mut()));

        assert!(other_held);
        assert_eq!(in_that_read, answered_one(), "nudging: {nudging}");
    }
}

/// Pages shorter than the follower asked for, as the port allows, hide no ending: it reads on
/// until a page is empty.
///
/// Holds `endings-reach-the-sender`.
///
/// Scenario: `bo` has taken `task-1`; `ana` waits on `message-1`, the follower running; the store
/// gives one entry a page from now on; a writer that nudges nothing lands three seats; then `bo`
/// answers `task-1` through the machine, and the follower is polled once.
///
/// Expected behavior:
/// - the wait ends at that poll: `task-1` closed by `answer`, four entries behind the follower's
///   place.
#[test]
fn short_pages_hide_no_ending() {
    let (world, machine, bells) = sent("short pages", None);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let ana = principal("ana");
    let read = reading("ana", message());
    let mut wait = pin!(machine.wait(&ana, &read, None));
    held(wait.as_mut());
    machine.store().short_pages(1);
    let quiet = world.another();
    for one in 0..3 {
        let who = format!("q{one}");
        let made = made(&who, None, &format!("{who}'s seat"), register(&who));
        landed(answered(quiet.admit(&principal(&who), &made, b"content")));
    }

    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "answer",
        answer("task-1"),
    ));
    follows(follower.as_mut());
    let at_once = told(poll(wait.as_mut()));

    assert_eq!(at_once, answered_one());
}

/// A follower whose place is too old, as after a restore, starts at the head, wakes every wait
/// once, and reads on: a later ending is not missed.
///
/// Holds `endings-reach-the-sender`.
///
/// Scenario: `bo` has taken `task-1`; `ana` sends `ping?`, and waits on `message-1` with a waker
/// that counts, the follower running; the store answers the next page that the place is too old;
/// `bo` takes `task-2`, and the follower is polled; then `bo` answers `task-1`, and the follower is
/// polled again.
///
/// Expected behavior:
/// - the follower runs on at both polls;
/// - the wait is woken once by the start at the head, and is held again;
/// - after the answer it ends: `task-1` closed by `answer`.
#[test]
fn a_follower_whose_place_is_too_old_wakes_every_wait_and_reads_on() {
    let (_world, machine, bells) = sent("a place too old", None);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    landed(act(
        &machine,
        "ana",
        Some(agent("ana")),
        "ping?",
        send(agent("bo"), "ping?"),
    ));
    follows(follower.as_mut());
    let ana = principal("ana");
    let read = reading("ana", message());
    let mut wait = pin!(machine.wait(&ana, &read, None));
    let counts = OnWake::new(|| {});
    let began_held = poll_with(wait.as_mut(), &counts).is_pending();

    machine.store().too_old(1);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take 2",
        take("task-2"),
    ));
    let first = poll(follower.as_mut()).is_pending();
    let woken = counts.woken();
    let after = told(poll(wait.as_mut()));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "answer",
        answer("task-1"),
    ));
    let second = poll(follower.as_mut()).is_pending();
    let ended = told(poll(wait.as_mut()));

    assert!(began_held);
    assert_eq!((first, second), (true, true));
    assert_eq!((woken, after), (1, Told::Held));
    assert_eq!(ended, answered_one());
}

/// A wait held while its store does not answer answers that failure when its follower fails,
/// before its deadline, never "not ended" on a position it cannot read.
///
/// Scenario: `ana` waits on `message-1` at 0, with no length stated, its deadline 60, the follower
/// running; at 30 the store stops answering its time, and the host calls the follower, which
/// stops; the wait is polled.
///
/// Expected behavior:
/// - the follower stops with the store unavailable;
/// - the wait answers that the store is unavailable at 30, before its deadline.
#[test]
fn a_wait_whose_store_does_not_answer_answers_that_failure_by_its_deadline() {
    let (world, machine, bells) = sent("an outage", None);
    let ana = principal("ana");
    let read = reading("ana", message());
    let mut wait = pin!(machine.wait(&ana, &read, None));
    {
        let mut follower = pin!(follow::follow(&machine, &bells));
        follows(follower.as_mut());
        held(wait.as_mut());
    }

    world.at(30);
    machine.store().fail_times(1_000);
    let stopped = poll(pin!(follow::follow(&machine, &bells)));
    let in_the_outage = told(poll(wait.as_mut()));

    assert_eq!(stopped, Poll::Ready(Failed::Store(Error::Unavailable)));
    assert_eq!(
        in_the_outage,
        Told::Failed(Failed::Store(Error::Unavailable))
    );
}
