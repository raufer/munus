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
use std::task::Poll;

use store::{Capability, Error, Store};

use crate::Ran;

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
}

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

/// Returns that the clause was not run, where the store lacks the capability it needs.
pub(crate) fn lacked<S: Store>(store: &S, capability: Capability) -> Option<Ran> {
    store
        .lacks()
        .contains(&capability)
        .then_some(Ran::Lacked(capability))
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

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::task::{Context, Poll, Wake, Waker};

    use super::give_way;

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
}
