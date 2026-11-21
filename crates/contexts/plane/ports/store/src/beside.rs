// SPDX-License-Identifier: Apache-2.0
//! What a store keeps beside the ledger, which takes no revision and is not in the hash chain
//! (§9, clause 7): a signal's last value (§1.3), a count of refusals, and the last time the
//! plane could admit anything for a space (§5).
//!
//! A signal's value carries the next time the kernel decided its thing falls due, so that a
//! heartbeat moves its registration's due time without a call of its own. It only moves a due
//! time that stands, and only where nothing has moved the fact since the signal was decided: a
//! signal never makes or removes a fact's due time, so a late one cannot bring back what a step
//! ended.

use kernel::shape::ledger::{Bookmark, Id, Signal, Space, Time};
use kernel::shape::machine::Refusal;
use kernel::shape::parties::Author;

use crate::Error;

/// Names what a store keeps beside the ledger, which takes no revision.
pub trait Beside {
    /// Keeps a signal's last value, for what it names, in place of the one before, whatever
    /// its time: a store keeps what it is given, and decides nothing. `decided` is the place in
    /// the order its decider read at.
    ///
    /// Where the value states a due time, the fact it names has a due time, and that fact's last
    /// step is at or before `decided` in the order of bookmarks, the fact's due time becomes the
    /// value's, earlier or later, in the same write. Otherwise no due time moves: where the value
    /// states none, where the fact has no due time or there is no such fact, where a step moved
    /// the fact after `decided`, where the entry of the fact's last step cannot be found, and where
    /// `decided` names no entry the space holds, its generation and revision both, as a place a
    /// restore lost.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when the value's time, its due time, or the generation or revision
    /// of `decided` is not below 2^63; [`Error::Unavailable`] when the store does not answer;
    /// [`Error::NotBuilt`] when the store has not built the call.
    fn keep(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
        kept: Kept,
        decided: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send;

    /// Returns a signal's last value, for what it names, or none where none was kept.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the store does not answer; [`Error::Unreadable`] when what
    /// it holds does not read back; [`Error::NotBuilt`] when the store has not built the call.
    fn signal(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
    ) -> impl Future<Output = Result<Option<Kept>, Error>> + Send;

    /// Counts a refusal, by its code, its rule and its author, and returns the count after. Its
    /// author is the principal and the seat it named, the scope's owner, or the plane, and never
    /// the capacity or the chain of holds it named; the owner is an author apart from the same
    /// principal at a seat, and the nearest names are not counted by.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the store does not answer; [`Error::NotBuilt`] when the
    /// store has not built the call.
    fn count(
        &self,
        space: &Space,
        refusal: &Refusal,
        author: &Author,
    ) -> impl Future<Output = Result<u64, Error>> + Send;

    /// Keeps the last time the plane could admit anything for the space, in place of the one
    /// before, whatever its time.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when the time is not below 2^63; [`Error::Unavailable`] when the store does not answer; [`Error::NotBuilt`] when the
    /// store has not built the call.
    fn keep_last_able(
        &self,
        space: &Space,
        at: Time,
    ) -> impl Future<Output = Result<(), Error>> + Send;

    /// Returns the last time the plane could admit anything for the space, or none where none
    /// was kept.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the store does not answer; [`Error::NotBuilt`] when the
    /// store has not built the call.
    fn last_able(&self, space: &Space) -> impl Future<Output = Result<Option<Time>, Error>> + Send;
}

/// Holds a signal's last value: when it came, what it says, and when what it names next falls
/// due.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// When it came.
    pub at: Time,
    /// The bytes the plane wrote of its value.
    pub value: Vec<u8>,
    /// When what it names next falls due, as the kernel decided, or none: the whole next due
    /// time decided there, which moves the fact's own as [`Beside::keep`] says.
    pub due: Option<Time>,
}
