// SPDX-License-Identifier: Apache-2.0
//! What followers ask of the embedded store: the feed from a cursor, and a follower's cursor
//! saved and read.
//!
//! The feed reads a space's entries after a cursor in one transaction, so that a page is of one
//! revision: it first holds that the cursor is the empty cursor or the bookmark of an entry the
//! space holds, and says the cursor is too old otherwise; then it gives each entry after it, in
//! revision order, at most `limit`, with what the plane wrote of it and its content. A cursor
//! that names a number not below 2^63 names no entry, so it is too old.
//!
//! A follower's cursor is kept in one statement, by its space and its follower, in place of the
//! one before, whatever it names; a cursor not below 2^63 is too large and is not kept. It takes no
//! revision.

use std::future::ready;

use kernel::shape::ledger::{Bookmark, Generation, Name, Revision, Space};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use store::{Error, Fed, Feed, Followers};

use crate::fault::fault;
use crate::keys::{self, natural, number};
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
        follower: &Name,
        space: &Space,
        at: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        ready(saved(&self.connection(), follower, space, at))
    }

    fn cursor(
        &self,
        follower: &Name,
        space: &Space,
    ) -> impl Future<Output = Result<Option<Bookmark>, Error>> + Send {
        ready(cursor(&self.connection(), follower, space))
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

/// The statement that keeps a follower's cursor in a space in place of the one before.
pub(crate) const SAVE: &str = "INSERT INTO cursor (space, follower, generation, revision)
     VALUES (?1, ?2, ?3, ?4)
     ON CONFLICT (space, follower) DO UPDATE SET generation = excluded.generation,
         revision = excluded.revision";

/// The statement that reads a follower's cursor in a space.
pub(crate) const CURSOR: &str =
    "SELECT generation, revision FROM cursor WHERE space = ?1 AND follower = ?2";

/// Keeps a follower's cursor in a space in place of the one before, in one statement.
fn saved(
    connection: &Connection,
    follower: &Name,
    space: &Space,
    at: Bookmark,
) -> Result<(), Error> {
    let (generation, revision) = (number(at.generation.0)?, number(at.revision.0)?);
    connection
        .execute(
            SAVE,
            params![keys::space(space), follower.0, generation, revision],
        )
        .map_err(fault)?;
    Ok(())
}

/// Returns a follower's saved cursor in a space, or none where none was saved.
fn cursor(
    connection: &Connection,
    follower: &Name,
    space: &Space,
) -> Result<Option<Bookmark>, Error> {
    let kept: Option<(i64, i64)> = connection
        .query_row(CURSOR, params![keys::space(space), follower.0], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()
        .map_err(fault)?;
    kept.map(|(generation, revision)| {
        Ok(Bookmark {
            generation: Generation(natural(generation)?),
            revision: Revision(natural(revision)?),
        })
    })
    .transpose()
}
