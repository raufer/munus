// SPDX-License-Identifier: Apache-2.0
//! The child of the control with no journal, held inside its fault: it commits as the store
//! does, through the one write, and inside its fourth step, once the step's rows are written and
//! before the space's head moves, it says the harness's word that it holds there and waits until
//! it is ended; the parent ends it only once it has said so.
//!
//! With the cache of one page that spills, all but the last pages the step made dirty are on the
//! file there, and the head is not; so the file a kill leaves holds a step half-written, whatever
//! page SQLite still keeps.

use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use kernel::shape::ledger::{Grouped, Measure, Space, Time, Window};
use store::{By, Commit, Error, Ledger, Read, Step, Summed};
use store_suite::kills::Word;

use super::{Still, say};
use crate::Embedded;
use crate::commit::committed;

/// The step, counted from the child's opening, inside which a child with no journal holds.
pub(super) const HOLDS_AT: u64 = 4;

/// A handle on the store that passes every call of the port to it, and commits through the one
/// write, holding inside the step it commits as its [`HOLDS_AT`]th.
pub(super) struct Holding<'a> {
    /// The store.
    store: &'a Embedded<Still>,
    /// How many commits it was asked.
    asked: AtomicU64,
    /// The last step its child began.
    begun: AtomicU64,
    /// MEASURING: whether it marks each step's rows written, in place of holding.
    marks: bool,
}

impl<'a> Holding<'a> {
    /// Returns a handle on `store` that holds inside its fourth commit.
    pub(super) const fn new(store: &'a Embedded<Still>) -> Self {
        Self {
            store,
            asked: AtomicU64::new(0),
            begun: AtomicU64::new(0),
            marks: false,
        }
    }

    /// MEASURING: returns a handle on `store` that never holds and says `written` once each
    /// step's rows are written.
    pub(super) const fn marking(store: &'a Embedded<Still>) -> Self {
        Self {
            store,
            asked: AtomicU64::new(0),
            begun: AtomicU64::new(0),
            marks: true,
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
        let committed = committed(
            &mut self.store.connection(),
            &step,
            |_| Ok(()),
            |_| {
                if self.marks {
                    super::line("written");
                } else if asked == HOLDS_AT {
                    hold(self.begun.load(Ordering::SeqCst));
                }
                Ok(())
            },
        );
        std::future::ready(committed)
    }
}
