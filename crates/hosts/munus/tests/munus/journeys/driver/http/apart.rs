// SPDX-License-Identifier: Apache-2.0
//! The runs through a running munus made at once: each run on a thread of its own, all in one
//! scope, beside what the caller runs on its own thread. A scope joins every thread before it
//! returns or lets a panic leave, so every run's driver is dropped, and every server it started
//! killed, before a failure of a run, or of what runs beside them, leaves the test. Threads left
//! unjoined would be cut off when the test's process ends, and their servers, their parent gone,
//! would go on listening.

use std::panic;
use std::sync::Arc;
use std::thread;

use kit::journey::{Came, JOURNEYS, Journey, Under};
use kit::scoreboard::{Run, Tier};

use super::Http;
use crate::journeys::driver::unread::Unread;

/// Runs `inside` on this thread while every journey's runs through a running munus are made, each
/// through a fresh driver on a thread of its own, whose server keeps its store in a directory
/// where the journey starts it again and in memory where it does not; returns what `inside` gave,
/// and the runs in the kit's order, each with what its calls answered that the kit does not read.
///
/// # Panics
///
/// As `inside` or a run panicked, once every run's thread has ended.
pub fn beside<T>(inside: impl FnOnce() -> T) -> (T, Vec<(Run, Vec<Unread>)>) {
    let run = |journey: &'static Journey, under| {
        let mut driver = if journey.restarts {
            Http::kept()
        } else {
            Http::default()
        };
        let came = (journey.run)(&mut driver, under);
        (came, driver.unread().to_vec())
    };
    apart(&listed(), run, inside)
}

/// Every journey written, under each thing it runs under, in the kit's order.
fn listed() -> Vec<(&'static Journey, Under)> {
    (JOURNEYS.iter())
        .flat_map(|journey| journey.under.iter().map(move |under| (journey, *under)))
        .collect()
}

/// Runs `inside` on this thread while `run` makes each of `listed` through a running munus on a
/// thread of its own, all in one scope; returns what `inside` gave, and the runs in `listed`'s
/// order, each with what `run` gave beside it.
///
/// # Panics
///
/// As `inside` or a run panicked, once every run's thread has ended.
fn apart<T, U, F>(
    listed: &[(&'static Journey, Under)],
    run: F,
    inside: impl FnOnce() -> T,
) -> (T, Vec<(Run, U)>)
where
    F: Fn(&'static Journey, Under) -> (Came, U) + Send + Sync + 'static,
    U: Send,
{
    let run = Arc::new(run);
    thread::scope(|scope| {
        let started: Vec<_> = (listed.iter())
            .map(|&(journey, under)| {
                let run = Arc::clone(&run);
                scope.spawn(move || {
                    let (came, beside) = run(journey, under);
                    let tier = Tier::ThroughARunningMunus;
                    let run = Run {
                        journey,
                        tier,
                        under,
                        came,
                    };
                    (run, beside)
                })
            })
            .collect();
        let inside = inside();
        let runs = (started.into_iter())
            .map(|started| {
                started
                    .join()
                    .unwrap_or_else(|panicked| panic::resume_unwind(panicked))
            })
            .collect();
        (inside, runs)
    })
}

/// Whether the process `pid` is still running, as `kill -0` reads it.
fn running(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// A panic, of a run or of what runs beside the runs, leaves no server of theirs running: every
/// run's thread ends, and its server is killed, before the panic leaves.
///
/// Scenario: three of the kit's runs made at once, each opening a space through a driver of its
/// own, which starts the built program, beside one more call on the test's thread. The three and
/// that call wait until every server has started; then one of them panics, and each run that does
/// not holds its server a quarter of a second more before it ends. The case is made twice: once
/// the first run panics, once the call beside them does. The test catches the panic, then reads,
/// for each server, whether its process is still running.
///
/// Expected behavior:
/// - in each case, the runs and what runs beside them panic, as the one that panicked did;
/// - three servers started in each case;
/// - none of them is still running once the panic has left.
#[test]
fn a_panic_of_a_run_or_beside_the_runs_leaves_no_server_of_theirs_running() {
    use std::sync::mpsc::channel;
    use std::sync::{Barrier, Mutex, PoisonError};
    use std::time::Duration;

    use kit::Driver as _;

    let listed = &listed()[..3];
    let first = (listed[0].0.word, listed[0].1);
    for run_panics in [true, false] {
        let started = Arc::new(Barrier::new(listed.len() + 1));
        let pids = Arc::new(Mutex::new(Vec::new()));
        let (started_too, pids_too) = (Arc::clone(&started), Arc::clone(&pids));
        let run = move |journey: &'static Journey, under: Under| {
            let mut driver = Http::default();
            let opened = driver.open();
            let pid = driver.pid();
            pids_too
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(pid);
            started_too.wait();
            assert!(
                !(run_panics && (journey.word, under) == first),
                "a run fails mid-way"
            );
            // A channel no one sends on holds the server a quarter of a second.
            let (_tell, hold) = channel::<()>();
            let _held = hold.recv_timeout(Duration::from_millis(250));
            let came = if opened == kit::Answer::Done(()) {
                Came::Held
            } else {
                Came::NotBuilt {
                    step: "open",
                    what: format!("{opened:?}"),
                }
            };
            (came, ())
        };
        let beside = || {
            started.wait();
            assert!(run_panics, "what runs beside the runs fails");
        };

        let panicked = panic::catch_unwind(panic::AssertUnwindSafe(|| apart(listed, run, beside)));

        let pids = pids.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let still: Vec<u32> = pids
            .iter()
            .flatten()
            .copied()
            .filter(|pid| running(*pid))
            .collect();
        assert!(panicked.is_err(), "the run panics: {run_panics}");
        assert_eq!(
            pids.iter().flatten().count(),
            3,
            "the run panics: {run_panics}"
        );
        assert_eq!(still, Vec::<u32>::new(), "the run panics: {run_panics}");
    }
}
