// SPDX-License-Identifier: Apache-2.0
//! The child of the kill harness's pair, held inside its fourth step: it commits as the store
//! does, through the one write opened by the opening its half names, and inside that step, once
//! the commit's first flight is answered, the head moved and nothing else written, it says the
//! harness's word that it holds there and waits until it is ended; the parent ends it only once it
//! has said so.

// jscpd:ignore-start: the kill harness's glue is each store's own, as the embedded store's is, until one crate of tests holds it
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use kernel::shape::ledger::{Grouped, Measure, Space, Time, Window};
use store::{By, Commit, Error, Ledger, Read, Step, Summed};
use store_suite::kills::Word;

use super::say;
use crate::Postgres;
use crate::commit::committed;

/// The step, counted from the child's opening, inside which a child of the pair holds.
pub(super) const HOLDS_AT: u64 = 4;

/// A handle on the store that passes every call of the port to it, and commits through the one
/// write opened by `opening`, holding inside the step it commits as its [`HOLDS_AT`]th.
pub(super) struct Holding<'a> {
    /// The store.
    store: &'a Postgres,
    /// What opens each commit's first flight.
    opening: &'static str,
    /// How many commits it was asked.
    asked: AtomicU64,
    /// The last step its child began.
    begun: AtomicU64,
}

impl<'a> Holding<'a> {
    /// Returns a handle on `store` whose commits `opening` opens, and that holds inside its fourth.
    pub(super) const fn new(store: &'a Postgres, opening: &'static str) -> Self {
        Self {
            store,
            opening,
            asked: AtomicU64::new(0),
            begun: AtomicU64::new(0),
        }
    }

    /// Keeps the word its child said, so that it says which step it holds inside.
    pub(super) fn heard(&self, word: &Word) {
        if let &Word::Begun(k) = word {
            self.begun.store(k, Ordering::SeqCst);
        }
    }
}

/// Says that the child holds inside step `k`, and waits until it is ended.
fn hold(k: u64) -> ! {
    say(&Word::Held(k));
    loop {
        // A thread parked with no one to wake it waits until the process is ended; a spurious
        // wake parks it again.
        thread::park();
    }
}
// jscpd:ignore-end

// jscpd:ignore-start: a handle that passes the port's calls through names each as the port states it, as the suite's wrapper of faults does
impl Ledger for Holding<'_> {
    fn read(&self, space: &Space, by: By) -> impl Future<Output = Result<Read, Error>> + Send {
        self.store.read(space, by)
    }

    fn sum(
        &self,
        space: &Space,
        measure: &Measure,
        group: &[Grouped],
        window: Window,
        now: Time,
    ) -> impl Future<Output = Result<Summed, Error>> + Send {
        self.store.sum(space, measure, group, window, now)
    }

    fn time(&self) -> impl Future<Output = Result<Time, Error>> + Send {
        self.store.time()
    }
    // jscpd:ignore-end

    fn commit(&self, step: Step) -> impl Future<Output = Result<Commit, Error>> + Send {
        let asked = self.asked.fetch_add(1, Ordering::SeqCst) + 1;
        async move {
            let point = || {
                if asked == HOLDS_AT {
                    hold(self.begun.load(Ordering::SeqCst));
                }
            };
            committed(self.store, &step, self.opening, point).await
        }
    }
}
