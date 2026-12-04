// SPDX-License-Identifier: Apache-2.0
//! What the courier asks of a store: what is due by a time, across the spaces (§8.2).
//!
//! The courier finds here the spaces that have something due, and then reads each space by
//! its due time through [`Ledger::read`](crate::Ledger::read), at one revision, before its
//! reactions are committed as steps. Nothing reserves an item: a store has no expiry of its
//! own, and an item is gone from the list once a step moves what it names.
//!
//! The list has one order, of due time, then space, then the fact's id, each by its bytes, so
//! that it is read on from an item: a space whose items stand at the head of the list, one the
//! courier cannot yet pass among them, never hides the spaces after it from a reader that reads
//! on past it.
//!
//! What falls due by a time falls due at or before it, here and in a read by due time
//! ([`By::Due`](crate::By::Due)). A fact has one due time at most, so it is one item of the due
//! list whatever kinds of signal are kept about it: a step makes, moves or removes it (the
//! [`Keys::due`](crate::Keys::due) it states), and a signal only moves one that stands, as
//! [`Beside::keep`](crate::Beside::keep) says.

use kernel::shape::ledger::{Id, Space, Time};

use crate::Error;

/// Names what the courier asks of a store: what is due by a time.
pub trait Courier {
    /// Returns what falls due at or before a time, in every space, in the order of due time, then
    /// space, then the fact's id, each by its bytes; after the item `after` in that order where
    /// one is given, whether the list still holds it or not; at most `limit` of them, for a limit
    /// of at least one.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when `by`, or the time of `after`, is not below 2^63;
    /// [`Error::Unavailable`] when the store does not answer; [`Error::NotBuilt`] when the store
    /// has not built the call.
    fn due(
        &self,
        by: Time,
        after: Option<&Due>,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<Due>, Error>> + Send;
}

/// Names a space, a fact in it that falls due, and when: an item of the due list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    /// The space.
    pub space: Space,
    /// The fact that falls due.
    pub about: Id,
    /// Its due time.
    pub at: Time,
}
