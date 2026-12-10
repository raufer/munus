// SPDX-License-Identifier: Apache-2.0
//! The wrapper that injects faults at the port's edge: it holds a store, and makes its next
//! commit or keep fail at a named point, before it or after it and before its answer: the keeps
//! beside the ledger, of a pull's turn and of a signal's last value, plain or over the value read,
//! are the calls beside the commit that may or may not have kept what they were given.
//!
//! Both points answer [`Error::Unavailable`], which the port gives where "the step may or may
//! not have landed": before the call, the store never sees it; before the answer, the store
//! takes it and its answer is lost. A point is armed for the next of those calls alone. Every
//! other call of every group passes through, so a wrapped store has exactly the groups of the
//! store it holds. A call the port gives a default does not stop this crate's build when it is
//! added, so the wrapper names every call of the port, defaulted or not, and a test of its own
//! holds that each defaulted call reaches the store.

use std::sync::{Mutex, PoisonError};

use kernel::shape::ledger::{Bookmark, Grouped, Id, Measure, Name, Signal, Space, Time, Window};
use kernel::shape::machine::Refusal;
use kernel::shape::parties::Author;
use kernel::shape::seats::{Region, Seat};
use store::{
    Begun, Beside, By, Capability, Commit, Content, Counted, Courier, Due, Era, Error, Feed,
    Followers, Keep, Kept, Ledger, Operator, Read, SeatHead, Sink, Step, Store, Summed, Supply,
    Turn, TurnBy, Turns, Work,
};

/// Names where the wrapper injects a fault into a commit or a keep.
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
    /// Before the call: the store never sees it, and nothing lands or is kept.
    BeforeTheCommit,
    /// After the call and before its answer: the store takes it, and its answer is lost.
    BeforeTheAnswer,
}

/// Holds a store, and injects a fault into its next commit or keep at the point armed.
#[derive(Debug)]
pub struct Faults<S> {
    /// The store every call reaches.
    store: S,
    /// The point armed for the next commit or keep, or none.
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

    /// Arms a point for the next commit or keep alone, in place of one armed before.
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

    // jscpd:ignore-start: a wrapper names each call as the port states it, and passes it through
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
    // jscpd:ignore-end

    fn turns(
        &self,
        space: &Space,
        by: TurnBy,
    ) -> impl Future<Output = Result<Turns, Error>> + Send {
        self.store.turns(space, by)
    }

    fn content(
        &self,
        space: &Space,
        at: Bookmark,
    ) -> impl Future<Output = Result<Content, Error>> + Send {
        self.store.content(space, at)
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

/// Makes the keep of a signal's value that `call` makes as the point `armed` says: before the
/// call, not at all, and unavailable; before its answer, made, and unavailable in place of what it
/// answered, as a commit's: the value may be kept, and its signaller is told only that it may or
/// may not have been; with none armed, made.
async fn at<T, F: Future<Output = Result<T, Error>>>(
    armed: Option<Point>,
    call: impl FnOnce() -> F,
) -> Result<T, Error> {
    match armed {
        Some(Point::BeforeTheCommit) => Err(Error::Unavailable),
        Some(Point::BeforeTheAnswer) => {
            let _lost = call().await;
            Err(Error::Unavailable)
        }
        None => call().await,
    }
}

impl<S: Beside + Sync> Beside for Faults<S> {
    fn keep(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
        kept: Kept,
        decided: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        at(self.take(), move || {
            self.store.keep(space, signal, about, kept, decided)
        })
    }

    fn pull(
        &self,
        space: &Space,
        turn: Turn,
        read: Option<&[u8]>,
    ) -> impl Future<Output = Result<Keep, Error>> + Send {
        let armed = self.take();
        async move {
            match armed {
                Some(Point::BeforeTheCommit) => Err(Error::Unavailable),
                Some(Point::BeforeTheAnswer) => {
                    // As a commit's: the turn may be kept, and the puller is told only that it
                    // may or may not have been.
                    let _lost = self.store.pull(space, turn, read).await;
                    Err(Error::Unavailable)
                }
                None => self.store.pull(space, turn, read).await,
            }
        }
    }

    // jscpd:ignore-start: a wrapper names each call as the port states it
    fn keep_over(
        &self,
        space: &Space,
        (signal, about): (Signal, &Id),
        kept: Kept,
        decided: Bookmark,
        read: Option<&[u8]>,
    ) -> impl Future<Output = Result<Keep, Error>> + Send {
        at(self.take(), move || {
            self.store
                .keep_over(space, (signal, about), kept, decided, read)
        })
    }
    // jscpd:ignore-end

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
    fn due(
        &self,
        by: Time,
        after: Option<&Due>,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<Due>, Error>> + Send {
        self.store.due(by, after, limit)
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
