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

use kernel::shape::ledger::{Grouped, Id, Measure, Space, Time, Window};
use kernel::shape::seats::{Region, Seat};
use store::{Begun, By, Commit, Counted, Error, Ledger, Read, SeatHead, Step, Summed, Work};
use store::{TurnBy, Turns};
use store_suite::kills::Word;

use super::{Still, say};
use crate::Embedded;
use crate::commit::committed;

/// The step, counted from the child's opening, inside which a child of the pair holds.
pub(super) const HOLDS_AT: u64 = 4;

/// Names the one write the handle commits through, with the two points inside it: the embedded
/// store's own, and a stub's in a test of the handle.
pub(super) trait OneWrite: Ledger {
    /// Commits a step through the one write, running each point where the write has it.
    fn held(
        &self,
        step: &Step,
        inside: impl FnOnce(),
        written: impl FnOnce(),
    ) -> Result<Commit, Error>;
}

impl OneWrite for Embedded<Still> {
    fn held(
        &self,
        step: &Step,
        inside: impl FnOnce(),
        written: impl FnOnce(),
    ) -> Result<Commit, Error> {
        committed(
            &mut self.connection(),
            step,
            |_| {
                inside();
                Ok(())
            },
            |_| {
                written();
                Ok(())
            },
        )
    }
}

/// A handle on the store that passes every call of the port to it, and commits through the one
/// write, holding inside the step it commits as its [`HOLDS_AT`]th.
pub(super) struct Holding<'a, S> {
    /// The store.
    store: &'a S,
    /// How many commits it was asked.
    asked: AtomicU64,
    /// The last step its child began.
    begun: AtomicU64,
}

impl<'a, S> Holding<'a, S> {
    /// Returns a handle on `store` that holds inside its fourth commit.
    pub(super) const fn new(store: &'a S) -> Self {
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
impl<S: OneWrite + Sync> Ledger for Holding<'_, S> {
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

    fn served(
        &self,
        space: &Space,
        seat: &Seat,
    ) -> impl Future<Output = Result<SeatHead, Error>> + Send {
        self.store.served(space, seat)
    }

    fn begun(
        &self,
        space: &Space,
        region: &Region,
    ) -> impl Future<Output = Result<Begun, Error>> + Send {
        self.store.begun(space, region)
    }

    fn worked(&self, space: &Space, hold: &Id) -> impl Future<Output = Result<Work, Error>> + Send {
        self.store.worked(space, hold)
    }

    fn counted(
        &self,
        space: &Space,
        group: (&Measure, &[Grouped]),
        window: Option<Window>,
        now: Time,
        without: Option<&Id>,
    ) -> impl Future<Output = Result<Counted, Error>> + Send {
        self.store.counted(space, group, window, now, without)
    }

    fn turns(
        &self,
        space: &Space,
        by: TurnBy,
    ) -> impl Future<Output = Result<Turns, Error>> + Send {
        self.store.turns(space, by)
    }

    fn time(&self) -> impl Future<Output = Result<Time, Error>> + Send {
        self.store.time()
    }
    // jscpd:ignore-end

    fn commit(&self, step: Step) -> impl Future<Output = Result<Commit, Error>> + Send {
        let asked = self.asked.fetch_add(1, Ordering::SeqCst) + 1;
        let committed = self.store.held(
            &step,
            || {
                if asked == HOLDS_AT {
                    awaited();
                }
            },
            || {
                if asked == HOLDS_AT {
                    hold(self.begun.load(Ordering::SeqCst));
                }
            },
        );
        std::future::ready(committed)
    }
}
