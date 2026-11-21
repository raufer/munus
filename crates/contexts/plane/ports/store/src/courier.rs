// SPDX-License-Identifier: Apache-2.0
//! What the courier asks of a store: what is due by a time, across the spaces (§8.2).
//!
//! The courier finds here the spaces that have something due, and then reads each space by
//! its due time through [`Ledger::read`](crate::Ledger::read), at one revision, before its
//! reactions are committed as steps. Nothing reserves an item: a store has no expiry of its
//! own, and an item is gone from the list once a step moves what it names.
//!
//! What falls due by a time falls due at or before it, here and in a read by due time
//! ([`By::Due`](crate::By::Due)). The last value of each kind of signal kept about one thing
//! with a due time is an item of its own, so one thing may come once for each kind.

use kernel::shape::ledger::{Id, Space, Time};

use crate::Error;

/// Names what the courier asks of a store: what is due by a time.
pub trait Courier {
    /// Returns what falls due at or before a time, in every space, the earliest first and in
    /// any order among those due at one time, at most `limit` of them, for a limit of at least
    /// one.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the store does not answer; [`Error::NotBuilt`] when the
    /// store has not built the call.
    fn due(&self, by: Time, limit: usize) -> impl Future<Output = Result<Vec<Due>, Error>> + Send;
}

/// Names a space, what in it falls due, and when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    /// The space.
    pub space: Space,
    /// What falls due: a fact, or what a signal names.
    pub about: Id,
    /// When it falls due.
    pub at: Time,
}
