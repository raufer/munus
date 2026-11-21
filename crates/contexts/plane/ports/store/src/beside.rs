// SPDX-License-Identifier: Apache-2.0
//! What a store keeps beside the ledger, which takes no revision and is not in the hash chain
//! (§9, clause 7): a signal's last value (§1.3), a count of refusals, and the last time the
//! plane could admit anything for a space (§5).
//!
//! A signal's value carries the next time the kernel decided it falls due, so that a heartbeat
//! moves its registration in the due list without a call of its own.

use kernel::shape::ledger::{Id, Signal, Space, Time};
use kernel::shape::machine::Refusal;
use kernel::shape::parties::Author;

use crate::Error;

/// Names what a store keeps beside the ledger, which takes no revision.
pub trait Beside {
    /// Keeps a signal's last value, for what it names, in place of the one before, whatever
    /// its time: a store keeps what it is given, and decides nothing.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when the value's time or its due time is not below 2^63;
    /// [`Error::Unavailable`] when the store does not answer; [`Error::NotBuilt`] when the
    /// store has not built the call.
    fn keep(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
        kept: Kept,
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
    /// When what it names next falls due, as the kernel decided, or none.
    pub due: Option<Time>,
}
