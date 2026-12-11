// SPDX-License-Identifier: Apache-2.0
//! The failures a server tells its log, folded while they repeat, on a log that keeps what it is
//! told: the ticks are the test's own calls, and the ticking loop is polled with no runtime.

use std::future::Future;
use std::pin::pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use cli::Error;
use cli::serve::{Event, Failed as Said, Failure, Logs};

use super::{Repeats, TICK, ticking};

/// A log that keeps every event it is told.
#[derive(Default)]
struct Kept(Mutex<Vec<Event>>);

impl Logs for Kept {
    fn event(&self, event: &Event) -> Result<(), Error> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(event.clone());
        Ok(())
    }
}

/// Returns the folds over a log that keeps what it is told, and that log.
fn kept() -> (Repeats, Arc<Kept>) {
    let log = Arc::new(Kept::default());
    (Repeats::new(Arc::clone(&log) as Arc<dyn Logs>), log)
}

/// Returns what `log` was told.
fn told(log: &Kept) -> Vec<Event> {
    log.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Returns the failure of the store in `dev` with the note `note`, said `repeated` times again.
fn said(note: &str, repeated: u64) -> Said {
    Said {
        space: "dev".to_owned(),
        kind: Failure::Store,
        note: note.to_owned(),
        repeated,
    }
}

/// Returns the courier's failure `note`, said `repeated` times again.
fn courier(note: &str, repeated: u64) -> Event {
    Event::CourierFailed(said(note, repeated))
}

/// Tells `repeats` the courier's failure `note`, `times` times.
fn courier_failed(repeats: &Repeats, note: &str, times: usize) {
    for _ in 0..times {
        repeats.told(Event::CourierFailed, said(note, 0));
    }
}

/// Ticks `repeats` `times` times.
fn ticked(repeats: &Repeats, times: usize) {
    for _ in 0..times {
        repeats.tick();
    }
}

/// A failure that repeats is written once, then by how many times it came again as each of its
/// windows ends with a count, and its windows double.
///
/// Scenario: the courier's failure `busy` told four times; one tick; told twice; one tick;
/// one tick more; then nothing for four ticks.
///
/// Expected behavior:
/// - after the four, the log holds `busy` once, with no count;
/// - the first tick, the end of a window of one tick, writes `busy` with `repeated` 3;
/// - the second does not end the window of two ticks, and the third writes `repeated` 2;
/// - the window of four that follows ends with no count, and writes nothing.
#[test]
fn a_failure_that_repeats_is_written_once_then_by_its_count_as_each_window_ends() {
    let (repeats, log) = kept();

    courier_failed(&repeats, "busy", 4);
    let once = told(&log);
    repeats.tick();
    courier_failed(&repeats, "busy", 2);
    repeats.tick();
    let mid = told(&log).len();
    repeats.tick();
    ticked(&repeats, 4);

    assert_eq!(once, [courier("busy", 0)]);
    assert_eq!(mid, 2);
    assert_eq!(
        told(&log),
        [courier("busy", 0), courier("busy", 3), courier("busy", 2)]
    );
}

/// A different failure is written at once, its own fold beside the first: another note, or
/// the same note told by another of the server's loops.
///
/// Scenario: the courier's failure `busy` told twice, then `gated` twice, then the follower's
/// failure `busy`, then the courier's `busy` again; then one tick.
///
/// Expected behavior:
/// - before the tick, the log holds, asserted whole, the courier's `busy`, its `gated` and the
///   follower's `busy`, each once;
/// - the tick writes the courier's `busy` with `repeated` 2 and `gated` with 1, in the order
///   their folds opened, and nothing of the follower's.
#[test]
fn a_different_failure_is_written_at_once() {
    let (repeats, log) = kept();

    courier_failed(&repeats, "busy", 2);
    courier_failed(&repeats, "gated", 2);
    repeats.told(Event::FollowerFailed, said("busy", 0));
    courier_failed(&repeats, "busy", 1);
    let before = told(&log);
    repeats.tick();

    let firsts = [
        courier("busy", 0),
        courier("gated", 0),
        Event::FollowerFailed(said("busy", 0)),
    ];
    assert_eq!(before, firsts);
    let mut after = firsts.to_vec();
    after.extend([courier("busy", 2), courier("gated", 1)]);
    assert_eq!(told(&log), after);
}

/// A fold closes once a window of the longest, a minute, ends with no repeat, so that the
/// failure's next coming is written at once; until then it is counted.
///
/// Scenario: what varies is how many ticks pass after the courier's failure `busy` is told once
/// and before it is told again: 122, the end of the windows of 1, 2, 4, 8, 16 and 32 ticks and
/// all but one of the window of 60 that follows; or 123.
///
/// Expected behavior:
/// - after 122 ticks, `busy` told again is counted, and the stop writes its count of 1;
/// - after 123, it is written at once with no count, and the stop writes nothing more.
#[test]
fn a_fold_closes_once_a_window_of_the_longest_ends_with_no_repeat() {
    let mut logs = Vec::new();
    for ticks in [122, 123] {
        let (repeats, log) = kept();
        courier_failed(&repeats, "busy", 1);
        ticked(&repeats, ticks);
        courier_failed(&repeats, "busy", 1);
        repeats.ended();
        logs.push(told(&log));
    }

    assert_eq!(
        logs,
        [
            [courier("busy", 0), courier("busy", 1)],
            [courier("busy", 0), courier("busy", 0)],
        ]
    );
}

/// At a stop every count still held is written, in the order the folds opened, and nothing is
/// held after it.
///
/// Scenario: the courier's failure `busy` told three times and `gated` once; the server stops;
/// then `busy` is told again.
///
/// Expected behavior:
/// - the stop writes `busy` with `repeated` 2, and nothing of `gated`, which came once;
/// - `busy` told after the stop is written at once.
#[test]
fn at_a_stop_every_count_still_held_is_written() {
    let (repeats, log) = kept();

    courier_failed(&repeats, "busy", 3);
    courier_failed(&repeats, "gated", 1);
    repeats.ended();
    courier_failed(&repeats, "busy", 1);

    assert_eq!(
        told(&log),
        [
            courier("busy", 0),
            courier("gated", 0),
            courier("busy", 2),
            courier("busy", 0),
        ]
    );
}

/// Past the most failures folded at once, a new failure ends the fold that opened first,
/// writing its count, and is folded itself.
///
/// Scenario: sixteen courier's failures, `0` to `15`, each told once, then `0` again; then a
/// seventeenth, `16`; then `16` again and one tick.
///
/// Expected behavior:
/// - the log holds the sixteen in order; then `0` with `repeated` 1, as its fold is ended; then
///   `16`; then the tick writes `16` with `repeated` 1.
#[test]
fn a_failure_past_the_most_folded_ends_the_oldest_fold() {
    let (repeats, log) = kept();

    for number in 0..16 {
        courier_failed(&repeats, &number.to_string(), 1);
    }
    courier_failed(&repeats, "0", 1);
    courier_failed(&repeats, "16", 2);
    repeats.tick();

    let mut expected: Vec<Event> = (0..16)
        .map(|number| courier(&number.to_string(), 0))
        .collect();
    expected.extend([courier("0", 1), courier("16", 0), courier("16", 1)]);
    assert_eq!(told(&log), expected);
}

/// The ticks wait while no fold is open, and come each second while one is, until it closes.
///
/// Scenario: the ticking loop polled once over folds with none open, each pause ending at
/// once, up to a thousand pauses, after which a pause never ends, so that a loop that never waits
/// is held there and the test fails rather than hangs; then the courier's failure `busy` told
/// twice, and the loop polled again.
///
/// Expected behavior:
/// - at the first poll it waits, having paused for nothing;
/// - at the second it waits again once the fold has closed, every pause a second long and as
///   many as the windows up to its close, 123, at least;
/// - the log holds `busy`, then `busy` with `repeated` 1.
#[test]
fn the_ticks_wait_while_no_fold_is_open() {
    let (repeats, log) = kept();
    let repeats = Arc::new(repeats);
    let paused = Mutex::new(Vec::new());
    let pause = |after: Duration| {
        let mut kept = paused.lock().unwrap_or_else(PoisonError::into_inner);
        kept.push(after);
        let ends = kept.len() <= 1_000;
        std::future::poll_fn(move |_| if ends { Poll::Ready(()) } else { Poll::Pending })
    };
    let mut looping = pin!(ticking(Arc::clone(&repeats), pause));
    let mut poll = || {
        looping
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending()
    };

    let idle = poll();
    let idle_pauses = paused.lock().unwrap_or_else(PoisonError::into_inner).len();
    courier_failed(&repeats, "busy", 2);
    let waiting = poll();

    assert!(idle && waiting);
    assert_eq!(idle_pauses, 0);
    let each = paused
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    assert!(each.len() >= 123, "{}", each.len());
    assert!(each.iter().all(|pause| *pause == TICK));
    assert_eq!(told(&log), [courier("busy", 0), courier("busy", 1)]);
}

/// A failure that comes at every tick is written six times in its first minute, at its first
/// coming and as its windows of 1, 2, 4, 8 and 16 ticks end, then once a minute at most, as its
/// windows of 32 ticks and of the longest end.
///
/// Scenario: the courier's failure `busy` told once, then told once more before each of 130
/// ticks; the ticks after which the log holds one more line than before are read, the first
/// coming's as tick 0.
///
/// Expected behavior:
/// - the log is told a line, asserted whole, at the ticks 0, 1, 3, 7, 15, 31, 63 and 123: six
///   within the first sixty, and sixty ticks apart from the 63rd on.
#[test]
fn a_failure_at_every_tick_is_written_six_times_in_its_first_minute_then_once_a_minute() {
    let (repeats, log) = kept();
    let mut written = Vec::new();

    courier_failed(&repeats, "busy", 1);
    if told(&log).len() == 1 {
        written.push(0);
    }
    for tick in 1..=130 {
        let before = told(&log).len();
        courier_failed(&repeats, "busy", 1);
        repeats.tick();
        if told(&log).len() > before {
            written.push(tick);
        }
    }

    assert_eq!(written, [0, 1, 3, 7, 15, 31, 63, 123]);
}
