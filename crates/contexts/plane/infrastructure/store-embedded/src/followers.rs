// SPDX-License-Identifier: Apache-2.0
//! What followers ask of the embedded store: the feed from a cursor, and a follower's cursor
//! saved and read, which is not built and answers [`Error::NotBuilt`].
//!
//! The feed reads a space's entries after a cursor in one transaction, so that a page is of one
//! revision: it first holds that the cursor is the empty cursor or the bookmark of an entry the
//! space holds, and says the cursor is too old otherwise; then it gives each entry after it, in
//! revision order, at most `limit`, with what the plane wrote of it and its content. A cursor
//! that names a number not below 2^63 names no entry, so it is too old.

use std::future::ready;

use kernel::shape::ledger::{Bookmark, Generation, Name, Revision, Space};
use rusqlite::{Connection, TransactionBehavior, params};
use store::{Error, Fed, Feed, Followers};

use crate::fault::fault;
use crate::keys::{self, natural};
use crate::{Clock, Embedded};

/// The empty cursor, which stands before every entry.
const EMPTY: Bookmark = Bookmark {
    generation: Generation(0),
    revision: Revision(0),
};

impl<C: Clock> Followers for Embedded<C> {
    fn feed(
        &self,
        space: &Space,
        after: Bookmark,
        limit: usize,
    ) -> impl Future<Output = Result<Feed, Error>> + Send {
        ready(fed(&mut self.connection(), space, after, limit))
    }

    fn save(
        &self,
        _: &Name,
        _: &Space,
        _: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        ready(Err(Error::NotBuilt))
    }

    fn cursor(
        &self,
        _: &Name,
        _: &Space,
    ) -> impl Future<Output = Result<Option<Bookmark>, Error>> + Send {
        ready(Err(Error::NotBuilt))
    }
}

/// Reads a space's entries after a cursor, in one transaction: at most `limit` of them in
/// revision order, or that the cursor is too old.
fn fed(
    connection: &mut Connection,
    space: &Space,
    after: Bookmark,
    limit: usize,
) -> Result<Feed, Error> {
    let at = connection
        .transaction_with_behavior(TransactionBehavior::Deferred)
        .map_err(fault)?;
    let kept = keys::space(space);
    let cursor = (
        i64::try_from(after.generation.0),
        i64::try_from(after.revision.0),
    );
    let (Ok(generation), Ok(revision)) = cursor else {
        return Ok(Feed::TooOld);
    };
    if after != EMPTY {
        let named = at
            .prepare("SELECT 1 FROM entry WHERE space = ?1 AND revision = ?2 AND generation = ?3")
            .map_err(fault)?
            .exists(params![kept, revision, generation])
            .map_err(fault)?;
        if !named {
            return Ok(Feed::TooOld);
        }
    }
    let entries = {
        let mut after_it = at
            .prepare(
                "SELECT entry.generation, entry.revision, entry.written, content.content
                 FROM entry JOIN content
                     ON content.space = entry.space AND content.revision = entry.revision
                 WHERE entry.space = ?1 AND entry.revision > ?2
                 ORDER BY entry.revision LIMIT ?3",
            )
            .map_err(fault)?;
        let found = after_it
            .query_map(
                params![kept, revision, i64::try_from(limit).unwrap_or(i64::MAX)],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .map_err(fault)?;
        found
            .map(|row| {
                let (generation, revision, written, content): (i64, i64, Vec<u8>, Vec<u8>) =
                    row.map_err(fault)?;
                Ok(Fed {
                    at: Bookmark {
                        generation: Generation(natural(generation)?),
                        revision: Revision(natural(revision)?),
                    },
                    written,
                    content,
                })
            })
            .collect::<Result<Vec<_>, Error>>()?
    };
    at.commit().map_err(fault)?;
    Ok(Feed::Entries(entries))
}
