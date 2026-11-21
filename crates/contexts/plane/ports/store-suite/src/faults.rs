// SPDX-License-Identifier: Apache-2.0
//! The wrapper that injects faults at the port's edge: it holds a store, and makes its next
//! commit fail at a named point, before the commit or after it and before its answer.
//!
//! Both points answer [`Error::Unavailable`], which the port gives where "the step may or may
//! not have landed": before the commit, the store never sees the step; before the answer, the
//! store commits it and its answer is lost. A point is armed for the next commit alone. Every
//! other call of every group passes through, so a wrapped store has exactly the groups of the
//! store it holds. The port's traits have no default calls, so a call added to a group stops
//! this crate's build until it is passed through here.

use std::sync::{Mutex, PoisonError};

use kernel::shape::ledger::{Bookmark, Id, Name, Signal, Space, Time};
use kernel::shape::machine::Refusal;
use kernel::shape::parties::Author;
use store::{
    Beside, By, Capability, Commit, Courier, Due, Era, Error, Feed, Followers, Kept, Ledger,
    Operator, Read, Sink, Step, Store, Supply,
};

/// Names where the wrapper injects a fault into a commit.
///
/// # Examples
///
/// ```
/// use munus_store_suite::Point;
///
/// assert_ne!(Point::BeforeTheCommit, Point::BeforeTheAnswer);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Point {
    /// Before the commit: the store never sees the step, and nothing lands.
    BeforeTheCommit,
    /// After the commit and before its answer: the store commits the step, and its answer is
    /// lost.
    BeforeTheAnswer,
}

/// Holds a store, and injects a fault into its next commit at the point armed.
#[derive(Debug)]
pub struct Faults<S> {
    /// The store every call reaches.
    store: S,
    /// The point armed for the next commit, or none.
    armed: Mutex<Option<Point>>,
}

impl<S> Faults<S> {
    /// Returns the store wrapped, with no point armed: every call passes through.
    pub const fn new(store: S) -> Self {
        Self {
            store,
            armed: Mutex::new(None),
        }
    }

    /// Arms a point for the next commit alone, in place of one armed before.
    pub fn arm(&self, point: Point) {
        *self.armed.lock().unwrap_or_else(PoisonError::into_inner) = Some(point);
    }

    /// Returns the point armed, and disarms it.
    fn take(&self) -> Option<Point> {
        self.armed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

impl<S: Ledger + Sync> Ledger for Faults<S> {
    fn read(&self, space: &Space, by: By) -> impl Future<Output = Result<Read, Error>> + Send {
        self.store.read(space, by)
    }

    fn time(&self) -> impl Future<Output = Result<Time, Error>> + Send {
        self.store.time()
    }

    fn commit(&self, step: Step) -> impl Future<Output = Result<Commit, Error>> + Send {
        let armed = self.take();
        async move {
            match armed {
                Some(Point::BeforeTheCommit) => Err(Error::Unavailable),
                Some(Point::BeforeTheAnswer) => {
                    // The answer is lost on its way back, whatever it was: the writer is told
                    // only that the step may or may not have landed.
                    let _lost = self.store.commit(step).await;
                    Err(Error::Unavailable)
                }
                None => self.store.commit(step).await,
            }
        }
    }
}

impl<S: Beside> Beside for Faults<S> {
    fn keep(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
        kept: Kept,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        self.store.keep(space, signal, about, kept)
    }

    fn signal(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
    ) -> impl Future<Output = Result<Option<Kept>, Error>> + Send {
        self.store.signal(space, signal, about)
    }

    fn count(
        &self,
        space: &Space,
        refusal: &Refusal,
        author: &Author,
    ) -> impl Future<Output = Result<u64, Error>> + Send {
        self.store.count(space, refusal, author)
    }

    fn keep_last_able(
        &self,
        space: &Space,
        at: Time,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        self.store.keep_last_able(space, at)
    }

    fn last_able(&self, space: &Space) -> impl Future<Output = Result<Option<Time>, Error>> + Send {
        self.store.last_able(space)
    }
}

impl<S: Courier> Courier for Faults<S> {
    fn due(&self, by: Time, limit: usize) -> impl Future<Output = Result<Vec<Due>, Error>> + Send {
        self.store.due(by, limit)
    }
}

impl<S: Followers> Followers for Faults<S> {
    fn feed(
        &self,
        space: &Space,
        after: Bookmark,
        limit: usize,
    ) -> impl Future<Output = Result<Feed, Error>> + Send {
        self.store.feed(space, after, limit)
    }

    fn save(
        &self,
        follower: &Name,
        space: &Space,
        at: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        self.store.save(follower, space, at)
    }

    fn cursor(
        &self,
        follower: &Name,
        space: &Space,
    ) -> impl Future<Output = Result<Option<Bookmark>, Error>> + Send {
        self.store.cursor(follower, space)
    }
}

// jscpd:ignore-start: the operator's four calls pass through alike, as the port states them alike
impl<S: Operator> Operator for Faults<S> {
    fn backup<K: Sink + Send>(
        &self,
        into: &mut K,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        self.store.backup(into)
    }

    fn restore<K: Supply + Send>(
        &self,
        from: &mut K,
        era: Era,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        self.store.restore(from, era)
    }

    fn export<K: Sink + Send>(
        &self,
        into: &mut K,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        self.store.export(into)
    }

    fn import<K: Supply + Send>(
        &self,
        from: &mut K,
        era: Era,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        self.store.import(from, era)
    }
}
// jscpd:ignore-end

impl<S: Store> Store for Faults<S> {
    fn lacks(&self) -> &[Capability] {
        self.store.lacks()
    }
}
