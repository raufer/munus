// SPDX-License-Identifier: Apache-2.0
//! What followers ask of a store on Postgres: the feed from a cursor, and a follower's cursor
//! saved and read.
//!
//! The feed is one statement, [`FEED`], which sees one snapshot, so that a page is of one
//! revision: it says whether the cursor is the empty cursor or the bookmark of an entry the space
//! holds, its generation and its revision both, and only then gives each entry after it, in
//! revision order, at most `limit`, by the entries' primary key, each with its content found by
//! one probe of the content's primary key. A cursor it does not name is too old; one that names a
//! number not below 2^63 names no entry, so it is too old with no statement sent.
//! `src/followers/tests.rs` holds the statement to its plan.
//!
//! A follower's cursor is kept in the fourth migration's table `cursor`, in one statement, by its
//! space and its follower, in place of the one before, whatever it names; a cursor not below 2^63
//! is too large and is not kept. It takes no revision.

use kernel::shape::ledger::{Bookmark, Generation, Name, Revision, Space};
use store::kept::keys::{self, natural, number};
use store::{Error, Fed, Feed, Followers};
use tokio_postgres::types::{ToSql, Type};

use crate::Postgres;
use crate::fault::{column, fault};

/// Whether the cursor is the empty one or names an entry of the space, and the entries after it,
/// each with its content.
pub(crate) const FEED: &str = "SELECT named.good, found.generation, found.revision, found.written,
        found.content
    FROM (SELECT ($2 = 0 AND $3 = 0) OR EXISTS (SELECT 1 FROM {s}.entry
            WHERE space = $1 AND revision = $3 AND generation = $2) AS good) AS named
    LEFT JOIN LATERAL (SELECT page.generation, page.revision, page.written,
            (SELECT content FROM {s}.content
                WHERE content.space = $1 AND content.revision = page.revision) AS content
        FROM (SELECT generation, revision, written FROM {s}.entry
            WHERE space = $1 AND revision > $3 AND named.good
            ORDER BY revision LIMIT $4) AS page) AS found ON true
    ORDER BY found.revision";

/// Keeps a follower's cursor in place of the one before.
const SAVE: &str = "INSERT INTO {s}.cursor (space, follower, generation, revision)
    VALUES ($1, $2, $3, $4)
    ON CONFLICT (space, follower) DO UPDATE SET generation = excluded.generation,
        revision = excluded.revision";

/// A follower's saved cursor.
const CURSOR: &str =
    "SELECT generation, revision FROM {s}.cursor WHERE space = $1 AND follower = $2";

impl Followers for Postgres {
    async fn feed(&self, space: &Space, after: Bookmark, limit: usize) -> Result<Feed, Error> {
        let (Ok(generation), Ok(revision)) = (number(after.generation.0), number(after.revision.0))
        else {
            return Ok(Feed::TooOld);
        };
        let kept = keys::space(space).as_bytes().to_vec();
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let parameters: [(&(dyn ToSql + Sync), Type); 4] = [
            (&kept, Type::BYTEA),
            (&generation, Type::INT8),
            (&revision, Type::INT8),
            (&limit, Type::INT8),
        ];
        let statement = self.sql(FEED);
        let client = self.client().await?;
        let rows = client
            .query_typed(&statement, &parameters)
            .await
            .map_err(fault)?;
        drop(client);
        let good: Option<bool> = rows.first().map(|row| column(row, 0)).transpose()?;
        if good != Some(true) {
            return Ok(Feed::TooOld);
        }
        let mut fed = Vec::new();
        for row in &rows {
            let generation: Option<i64> = column(row, 1)?;
            let revision: Option<i64> = column(row, 2)?;
            if let Some((generation, revision)) = generation.zip(revision) {
                fed.push(Fed {
                    at: Bookmark {
                        generation: Generation(natural(generation)?),
                        revision: Revision(natural(revision)?),
                    },
                    written: column(row, 3)?,
                    content: column(row, 4)?,
                });
            }
        }
        Ok(Feed::Entries(fed))
    }

    async fn save(&self, follower: &Name, space: &Space, at: Bookmark) -> Result<(), Error> {
        let (generation, revision) = (number(at.generation.0)?, number(at.revision.0)?);
        let (kept, named) = named(follower, space);
        let parameters: [(&(dyn ToSql + Sync), Type); 4] = [
            (&kept, Type::BYTEA),
            (&named, Type::BYTEA),
            (&generation, Type::INT8),
            (&revision, Type::INT8),
        ];
        let statement = self.sql(SAVE);
        let client = self.client().await?;
        client
            .execute_typed(&statement, &parameters)
            .await
            .map(drop)
            .map_err(fault)
    }

    async fn cursor(&self, follower: &Name, space: &Space) -> Result<Option<Bookmark>, Error> {
        let (kept, named) = named(follower, space);
        let statement = self.sql(CURSOR);
        let client = self.client().await?;
        let row = client
            .query_typed_opt(&statement, &[(&kept, Type::BYTEA), (&named, Type::BYTEA)])
            .await
            .map_err(fault)?;
        drop(client);
        row.map(|row| {
            Ok(Bookmark {
                generation: Generation(natural(column(&row, 0)?)?),
                revision: Revision(natural(column(&row, 1)?)?),
            })
        })
        .transpose()
    }
}

/// Returns a follower's keys as the statements take them: its space and its name.
fn named(follower: &Name, space: &Space) -> (Vec<u8>, Vec<u8>) {
    (
        keys::space(space).as_bytes().to_vec(),
        follower.0.as_bytes().to_vec(),
    )
}

#[cfg(test)]
mod tests;
