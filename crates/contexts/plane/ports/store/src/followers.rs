// SPDX-License-Identifier: Apache-2.0
//! What followers ask of a store: the feed of a space's entries from a cursor, in revision
//! order, or the one answer that the cursor is too old; and each follower's cursor, saved.
//!
//! A cursor is too old when it is not the empty cursor and names no entry the space's ledger
//! holds. The empty cursor stands before every entry and is never too old. After a restore, a
//! cursor past the restored head names no entry; refusing a cursor of an earlier generation that
//! still names one is the plane's (§9, clause 4).

use kernel::shape::ledger::{Bookmark, Name, Space};

use crate::Error;

/// Names what a follower asks of a store: the feed from a cursor, and its cursor kept.
pub trait Followers {
    /// Returns a space's entries after a cursor, in revision order, at most `limit` of them,
    /// for a limit of at least one: none where the cursor is at the head, and at least one where
    /// it is not; or says that the cursor is too old.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the store does not answer; [`Error::Unreadable`] when what
    /// it holds does not read back; [`Error::NotBuilt`] when the store has not built the call.
    fn feed(
        &self,
        space: &Space,
        after: Bookmark,
        limit: usize,
    ) -> impl Future<Output = Result<Feed, Error>> + Send;

    /// Saves a follower's cursor in a space, in place of the one before.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when the cursor's generation or revision is not below 2^63, and
    /// nothing is saved; [`Error::Unavailable`] when the store does not answer; [`Error::NotBuilt`] when the
    /// store has not built the call.
    fn save(
        &self,
        follower: &Name,
        space: &Space,
        at: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send;

    /// Returns a follower's saved cursor in a space, or none where none was saved.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the store does not answer; [`Error::NotBuilt`] when the
    /// store has not built the call.
    fn cursor(
        &self,
        follower: &Name,
        space: &Space,
    ) -> impl Future<Output = Result<Option<Bookmark>, Error>> + Send;
}

/// Gives a space's entries after a cursor, in revision order, or says the cursor is too old.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Feed {
    /// The entries after the cursor, none where it is at the head and at least one where it is
    /// not.
    Entries(Vec<Fed>),
    /// The cursor is not the empty cursor and names no entry the space's ledger holds.
    TooOld,
}

/// Holds one entry of the feed, as it was committed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fed {
    /// Its generation and revision.
    pub at: Bookmark,
    /// The bytes the plane wrote of it, its content left out.
    pub written: Vec<u8>,
    /// Its content, kept apart.
    pub content: Vec<u8>,
}
