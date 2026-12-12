// SPDX-License-Identifier: Apache-2.0
//! The kit's runs made at once: each journey's run, under each thing it runs under, on a thread of
//! its own, all in one scope, beside what the caller runs on its own thread. Each run is made
//! through a fresh driver and shares nothing with another, so the runs of a tier take as long as
//! the slowest of them, not as all of them together. A scope joins every thread before it returns
//! or lets a panic leave, so every run's driver is dropped before a failure of a run, or of what
//! runs beside them, leaves the test.

use std::panic;
use std::thread;

use kit::journey::{Came, JOURNEYS, Journey, Under};
use kit::scoreboard::{Run, Tier};

/// Every journey written, under each thing it runs under, in the kit's order.
pub fn listed() -> Vec<(&'static Journey, Under)> {
    (JOURNEYS.iter())
        .flat_map(|journey| journey.under.iter().map(move |under| (journey, *under)))
        .collect()
}

/// Runs `inside` on this thread while `run` makes each of `listed` in `tier` on a thread of its
/// own, all in one scope; returns what `inside` gave, and the runs in `listed`'s order, each with
/// what `run` gave beside it.
///
/// # Panics
///
/// As `inside` or a run panicked, once every run's thread has ended.
pub fn apart<T, U, F>(
    listed: &[(&'static Journey, Under)],
    tier: Tier,
    run: F,
    inside: impl FnOnce() -> T,
) -> (T, Vec<(Run, U)>)
where
    F: Fn(&'static Journey, Under) -> (Came, U) + Sync,
    U: Send,
{
    let run = &run;
    thread::scope(|scope| {
        let started: Vec<_> = (listed.iter())
            .map(|&(journey, under)| {
                scope.spawn(move || {
                    let (came, beside) = run(journey, under);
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
