// SPDX-License-Identifier: Apache-2.0
//! What a store's tests hand the suite: new places to keep a store in, handles opened on a
//! place, and their own way to run work at once.
//!
//! A clause opens a new place for itself, so no clause sees what another wrote. Clauses that
//! need several handles on one store open the same place again; a store that cannot give
//! several writers at once says so through [`Store::lacks`], and those clauses are not run on
//! it. The suite drives no future and starts no thread: work that must run beside the caller's,
//! a writer racing another or a reader beside a writer, goes through [`Factory::apart`], which a
//! store's tests give with whatever drives the store.

use std::future::poll_fn;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::task::Poll;

use store::{Error, Store};

use crate::judge;

/// Names how a store's tests hand the suite a store: a new place, handles on it, and a way to
/// run work at once.
pub trait Factory {
    /// Where one store is kept: a file, a database, a name in memory. It lives as long as the
    /// clause holds it, and what it holds may go when it is dropped.
    type Place: Send + Sync;

    /// A handle on the store kept at a place.
    type Opened: Store + Send + Sync + 'static;

    /// Returns a new place, which holds no ledger.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when no place can be made.
    fn place(&self) -> impl Future<Output = Result<Self::Place, Error>> + Send;

    /// Opens a handle on the store kept at `place`; each call opens another, as a connection
    /// of its own.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the store cannot be opened.
    fn open(&self, place: &Self::Place)
    -> impl Future<Output = Result<Self::Opened, Error>> + Send;

    /// Begins `work` at once, beside the caller's own, and returns a future of what it gives:
    /// a thread or a task of the store's own runtime. A writer that races another, and a
    /// reader beside a writer, run here, so that they run at once and not one after the other.
    fn apart<T, W>(&self, work: W) -> impl Future<Output = T> + Send
    where
        T: Send + 'static,
        W: Future<Output = T> + Send + 'static;

    /// Returns how many times a clause looks, giving way between looks, for work beside it to
    /// move before it calls that work lost and breaks: a reader's next read after a commit, a
    /// writer's next commit while a copy is taken, a copy that has not begun. Each look costs what
    /// the store's runtime makes a turn cost, so a store whose calls are right and slow, such as
    /// one over a network, gives more. A look costs what the caller's driver makes it cost, so a
    /// store's tests choose a driver that gives its thread to the system's scheduler at each look,
    /// and state patience as a count of the scheduler's turns.
    fn patience(&self) -> u64 {
        PATIENCE
    }
}

/// How many looks a clause gives work beside it, unless the factory gives another number.
const PATIENCE: u64 = 10_000_000;

/// Returns what a call answered, or what it answered in place of it, in words.
pub(crate) fn answered<T>(call: &str, answer: Result<T, Error>) -> Result<T, String> {
    answer.map_err(|error| format!("`{call}` answered `{}`", error.code()))
}

/// Returns a new place and a handle on it.
pub(crate) async fn fresh<F: Factory>(factory: &F) -> Result<(F::Place, F::Opened), String> {
    let place = answered("place", factory.place().await)?;
    let opened = answered("open", factory.open(&place).await)?;
    Ok((place, opened))
}

/// Returns another handle on the store kept at `place`.
pub(crate) async fn again<F: Factory>(factory: &F, place: &F::Place) -> Result<F::Opened, String> {
    answered("open", factory.open(place).await)
}

/// Gives way once to whatever else the caller's runtime has to run, so that a loop of calls
/// that answer at once does not hold a runtime of one thread for itself.
pub(crate) async fn give_way() {
    let mut given = false;
    poll_fn(|context| {
        if given {
            Poll::Ready(())
        } else {
            given = true;
            context.waker().wake_by_ref();
            Poll::Pending
        }
    })
    .await;
}

/// Holds, for each reader beside a writer, how many reads it has made and whether it has
/// stopped, so that the writer waits after each commit until each reader still reading has made
/// one more read: by a count, and no clock.
#[derive(Debug)]
pub(crate) struct Attended {
    /// Each reader's reads so far.
    reads: Vec<AtomicU64>,
    /// How many looks the writer gives each reader's next read.
    patience: u64,
    /// Whether each reader has stopped, however it ended.
    stopped: Vec<AtomicBool>,
}

impl Attended {
    /// Returns the counts of `readers` that have read nothing yet, each given `patience` looks
    /// for its next read.
    pub(crate) fn new(readers: usize, patience: u64) -> Self {
        Self {
            patience,
            reads: (0..readers).map(|_| AtomicU64::new(0)).collect(),
            stopped: (0..readers).map(|_| AtomicBool::new(false)).collect(),
        }
    }

    /// Counts one more read of reader `n`.
    pub(crate) fn read(&self, n: usize) {
        if let Some(reads) = self.reads.get(n) {
            reads.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// Says that reader `n` has stopped, however it ended.
    pub(crate) fn stop(&self, n: usize) {
        if let Some(stopped) = self.stopped.get(n) {
            stopped.store(true, Ordering::SeqCst);
        }
    }

    /// Returns each reader's reads so far.
    pub(crate) fn counts(&self) -> Vec<u64> {
        self.reads
            .iter()
            .map(|reads| reads.load(Ordering::SeqCst))
            .collect()
    }

    /// Returns the first reader still reading that has made no more reads than the counts given.
    fn waited_on(&self, before: &[u64]) -> Option<usize> {
        self.reads
            .iter()
            .zip(&self.stopped)
            .zip(before)
            .position(|((reads, stopped), was)| {
                !stopped.load(Ordering::SeqCst) && reads.load(Ordering::SeqCst) <= *was
            })
    }

    /// Waits until each reader has made more reads than the counts given, or has stopped, giving
    /// way between looks; after commit `commit`, a reader that made no read in the factory's
    /// patience
    /// breaks the clause, so that a read that never returns ends in words and not in a hang.
    pub(crate) async fn after(&self, before: &[u64], commit: u64) -> Result<(), String> {
        for _ in 0..self.patience {
            if self.waited_on(before).is_none() {
                return Ok(());
            }
            give_way().await;
        }
        self.waited_on(before).map_or(Ok(()), |reader| {
            Err(judge::unread(reader, commit, self.patience))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::task::{Context, Poll, Wake, Waker};

    use super::{Attended, give_way};

    /// A waker that keeps whether it was woken.
    struct Woken(AtomicBool);

    impl Wake for Woken {
        fn wake(self: Arc<Self>) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    /// Giving way is pending once, wakes its caller, and is then ready.
    ///
    /// Scenario: the future by which a loop of reads gives way to the rest of its runtime,
    /// polled twice with a waker that keeps whether it was woken.
    ///
    /// Expected behavior:
    /// - the first poll is pending, and wakes the caller to poll it again;
    /// - the second poll is ready.
    #[test]
    fn giving_way_is_pending_once_wakes_its_caller_and_is_then_ready() {
        let woken = Arc::new(Woken(AtomicBool::new(false)));
        let waker = Waker::from(Arc::clone(&woken));
        let mut context = Context::from_waker(&waker);
        let mut future = pin!(give_way());

        let first = future.as_mut().poll(&mut context);
        let was_woken = woken.0.load(Ordering::SeqCst);
        let second = future.as_mut().poll(&mut context);

        assert_eq!((first, was_woken), (Poll::Pending, true));
        assert_eq!(second, Poll::Ready(()));
    }

    /// Returns what a future gives, polled until it is ready, at most `polls` times.
    fn polled<F: Future>(future: F, polls: usize) -> Option<F::Output> {
        let mut future = pin!(future);
        let mut context = Context::from_waker(Waker::noop());
        (0..polls).find_map(|_| match future.as_mut().poll(&mut context) {
            Poll::Ready(given) => Some(given),
            Poll::Pending => None,
        })
    }

    /// A writer waits for each reader's next read only as long as its patience, and then names
    /// the reader that made none.
    ///
    /// Scenario: two readers beside a writer, given three looks each: after commit 4 the first
    /// reads once more and the second does not; then the second reads, and then the second
    /// stops while the first does not read.
    ///
    /// Expected behavior:
    /// - with the second unread, the wait ends after its looks and names reader 1 and commit 4;
    /// - once both read, the wait ends at once;
    /// - a reader that stopped is not waited on.
    #[test]
    fn a_writer_waits_for_each_reader_only_as_long_as_its_patience() {
        let attended = Attended::new(2, 3);
        let before = attended.counts();
        attended.read(0);

        let unread = polled(attended.after(&before, 4), 10);
        attended.read(1);
        let both = polled(attended.after(&before, 5), 10);
        let after_both = attended.counts();
        attended.stop(1);
        attended.read(0);
        let stopped = polled(attended.after(&after_both, 6), 10);

        assert_eq!(
            unread,
            Some(Err(
                "reader 1 beside the writer made no read after commit 4, in 3 looks of the \
                 writer giving way: its read did not return; if the store is right and slow, \
                 raise `Factory::patience`"
                    .to_owned()
            ))
        );
        assert_eq!(both, Some(Ok(())));
        assert_eq!(stopped, Some(Ok(())));
    }
}
