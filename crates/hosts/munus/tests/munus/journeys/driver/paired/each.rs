// SPDX-License-Identifier: Apache-2.0
//! Every journey's runs through the paired driver made at once, each on a thread of its own with
//! notes of its own, and what they found put together after, in the kit's order, as one test's
//! paired drivers would have found it one run after another.

use kit::journey::{Journey, Under};
use kit::scoreboard::{self, Tier};

use super::{Found, Notes, Paired};
use crate::journeys::driver::apart::{apart, listed};

impl Found {
    /// Adds what another paired driver found after what this one did.
    fn merge(&mut self, other: Self) {
        self.differences.extend(other.differences);
        for (kind, count) in other.calls {
            *self.calls.entry(kind).or_default() += count;
        }
        self.unread.extend(other.unread);
    }
}

/// Runs `inside` on this thread while every journey's runs are made in process, each through a
/// fresh paired driver on a thread of its own, its two stores named for `test`, the journey and
/// what the run is made under; returns what `inside` gave, the runs in the kit's order, and what
/// the paired drivers found, in that order.
pub fn each_beside<T>(
    test: &str,
    inside: impl FnOnce() -> T,
) -> (T, (Vec<scoreboard::Run>, Found)) {
    let run = |journey: &'static Journey, under: Under| {
        let notes = Notes::default();
        let name = format!("{test}-{}-{}", journey.word, under.word());
        let came = (journey.run)(&mut Paired::named(&name, &notes), under);
        (came, notes.take())
    };
    let (inside, made) = apart(&listed(), Tier::InProcess, run, inside);
    let mut found = Found::default();
    let mut runs = Vec::new();
    for (run, its) in made {
        runs.push(run);
        found.merge(its);
    }
    (inside, (runs, found))
}
