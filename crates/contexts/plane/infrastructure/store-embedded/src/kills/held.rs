// SPDX-License-Identifier: Apache-2.0
//! The child of the kill harness's pair, held inside its fourth step: it commits as the store
//! does, through the one write, and inside that step, once the step's rows are written and before
//! the space's head moves, it says the harness's word that it holds there and waits until it is
//! ended; the parent ends it only once it has said so.
//!
//! At the commit's first point of that step, before any row is written, it waits for one byte on
//! its standard input, so that the parent reads the store's files as the step found them. With
//! the cache of one page that spills, all but the last pages the step made dirty are out of
//! SQLite's cache at the hold, and the head is not: frames with no commit frame after them in the
//! write-ahead log, or, with no journal, pages over the database's own.

use std::io::Read as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use kernel::shape::ledger::{Grouped, Measure, Space, Time, Window};
use store::{By, Commit, Error, Ledger, Read, Step, Summed};
use store_suite::kills::Word;

use super::{Still, say};
use crate::Embedded;
use crate::commit::committed;

/// The step, counted from the child's opening, inside which a child of the pair holds.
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
}

impl<'a> Holding<'a> {
    /// Returns a handle on `store` that holds inside its fourth commit.
    pub(super) const fn new(store: &'a Embedded<Still>) -> Self {
        Self {
            store,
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

/// Waits until the parent says to go on, by one byte on the child's standard input.
fn awaited() {
    let mut byte = [0_u8; 1];
    // A parent that is gone ends the child: what the read answers changes nothing.
    let _ = std::io::stdin().read(&mut byte);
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
            |_| {
                if asked == HOLDS_AT {
                    awaited();
                }
                Ok(())
            },
            |_| {
                if asked == HOLDS_AT {
                    hold(self.begun.load(Ordering::SeqCst));
                }
                Ok(())
            },
        );
        std::future::ready(committed)
    }
}
