// SPDX-License-Identifier: Apache-2.0
//! The due list of the embedded store (§8.2): each fact's one due time, kept in the fact's own
//! column `due`, and the statements that read it and that a signal moves it by.
//!
//! A step writes the column with the fact, as it states it, and with it the fact's last move, the
//! revision of the step's last entry; a step that states the same due time again moves the fact
//! all the same. A signal kept with a due time moves a due time that stands, by [`MOVES`], in the
//! keep's own transaction (`beside`). What falls due is read by the seventh migration's two
//! indexes, which hold only the facts that have a due time: [`DUE`] and [`DUE_AFTER`] in every
//! space, against the time asked and never the store's clock, in the order of `fact_due`, which is
//! of the due time and then of the table's key, the space and the id, as an index of a table
//! without row ids is; [`DUE_IN_SPACE`] in one space, for the read by due time, in the store's own
//! order, the earliest first. `src/courier/tests.rs`
//! holds each statement to its plan. Nothing reserves an item and nothing expires one: the step
//! that does an item moves or removes its fact's due time.

use kernel::shape::ledger::{Id, Name, Space, Time};
use rusqlite::{Connection, params};
use store::{Courier, Due, Error};

use crate::fault::fault;
use crate::keys::{self, natural, number};
use crate::{Clock, Embedded};

/// Whether the fact a signal names has moved since the bookmark its decider read at: the space
/// holds it, and its last move is after that bookmark in the order of bookmarks, or the entry of
/// its last move cannot be found, or the bookmark names no entry the space holds, its generation
/// and its revision both: a count of one where so, else none. It is where [`MOVES`] would move
/// nothing for a fact that stands.
pub(crate) const MOVED: &str = "SELECT count(*) FROM fact WHERE space = ?1 AND id = ?2
     AND NOT COALESCE(((SELECT generation FROM entry
             WHERE entry.space = ?1 AND entry.revision = fact.revision), revision) <= (?3, ?4)
         AND EXISTS (SELECT 1 FROM entry WHERE entry.space = ?1 AND entry.revision = ?4
             AND entry.generation = ?3), 0)";

/// What falls due by a time in every space, in the order of due time, space and id, at most a
/// limit.
pub(crate) const DUE: &str =
    "SELECT space, id, due FROM fact WHERE due <= ?1 ORDER BY due, space, id LIMIT ?2";

/// What falls due by a time in every space after an item, its due time, space and id, in that
/// order, at most a limit.
pub(crate) const DUE_AFTER: &str = "SELECT space, id, due FROM fact
     WHERE due <= ?1 AND (due, space, id) > (?3, ?4, ?5) ORDER BY due, space, id LIMIT ?2";

/// The facts of one space whose due time has come by a time, the earliest first.
pub(crate) const DUE_IN_SPACE: &str =
    "SELECT id, written FROM fact WHERE space = ?1 AND due <= ?2 ORDER BY due";

/// Moves a fact's due time that stands to a signal's, where the fact's last move, the bookmark of
/// its last step's last entry, is at or before the bookmark its decider read at, in the order of
/// bookmarks: generation, then revision. Where that entry cannot be found the comparison is
/// unknown and nothing moves; every fact's last move names an entry while no entry is retired. The
/// bookmark its decider read at must name an entry the space holds, its generation and its
/// revision both: one a restore lost was read on a state that is gone, and moves nothing.
pub(crate) const MOVES: &str = "UPDATE fact SET due = ?3
     WHERE space = ?1 AND id = ?2 AND due IS NOT NULL
         AND ((SELECT generation FROM entry WHERE entry.space = ?1 AND entry.revision = fact.revision),
             revision) <= (?4, ?5)
         AND EXISTS (SELECT 1 FROM entry WHERE entry.space = ?1 AND entry.revision = ?5
             AND entry.generation = ?4)";

/// Returns what falls due at or before `by` in every space, after `after` where one is given, in
/// the order of due time, space and id, at most `limit` items; a limit past what SQLite's integer
/// holds reads every item.
fn due(
    connection: &Connection,
    by: Time,
    after: Option<&Due>,
    limit: usize,
) -> Result<Vec<Due>, Error> {
    let by = number(by.0)?;
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let row = |row: &rusqlite::Row<'_>| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
        ))
    };
    let found: Vec<(String, String, i64)> = match after {
        None => {
            let mut statement = connection.prepare(DUE).map_err(fault)?;
            let rows = statement
                .query_map(params![by, limit], row)
                .map_err(fault)?;
            rows.collect::<Result<_, _>>().map_err(fault)?
        }
        Some(item) => {
            let at = number(item.at.0)?;
            let (space, about) = (keys::space(&item.space), &item.about.0);
            let mut statement = connection.prepare(DUE_AFTER).map_err(fault)?;
            let rows = statement
                .query_map(params![by, limit, at, space, about], row)
                .map_err(fault)?;
            rows.collect::<Result<_, _>>().map_err(fault)?
        }
    };
    found
        .into_iter()
        .map(|(space, id, at)| {
            Ok(Due {
                space: Space(Name(space)),
                about: Id(id),
                at: Time(natural(at)?),
            })
        })
        .collect()
}

#[expect(
    clippy::unused_async_trait_impl,
    reason = "the statements run at the first poll and not at the call, so each body is async with nothing to await"
)]
impl<C: Clock> Courier for Embedded<C> {
    async fn due(&self, by: Time, after: Option<&Due>, limit: usize) -> Result<Vec<Due>, Error> {
        due(&self.connection(), by, after, limit)
    }
}

#[cfg(test)]
pub(crate) mod tests;
