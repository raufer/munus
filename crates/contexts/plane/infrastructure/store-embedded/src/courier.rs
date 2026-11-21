// SPDX-License-Identifier: Apache-2.0
//! The due list of the embedded store (§8.2): each fact's one due time, kept in the fact's own
//! column `due`, and the statements that read it and that a signal moves it by.
//!
//! A step writes the column with the fact, as it states it, and with it the fact's last move, the
//! revision of the step's last entry; a step that states the same due time again moves the fact
//! all the same. A signal kept with a due time moves a due time that stands, by [`MOVES`], in the
//! keep's own transaction (`beside`). What falls due is read by the seventh migration's two
//! indexes, which hold only the facts that have a due time: [`DUE`] in every space, the earliest
//! first, against the time asked and never the store's clock; [`DUE_IN_SPACE`] in one space, for
//! the read by due time, in the store's own order, the earliest first. `src/courier/tests.rs`
//! holds each statement to its plan. Nothing reserves an item and nothing expires one: the step
//! that does an item moves or removes its fact's due time.

use kernel::shape::ledger::{Id, Name, Space, Time};
use rusqlite::{Connection, params};
use store::{Courier, Due, Error};

use crate::fault::fault;
use crate::keys::{natural, number};
use crate::{Clock, Embedded};

/// What falls due by a time in every space, the earliest first, at most a limit.
pub(crate) const DUE: &str =
    "SELECT space, id, due FROM fact WHERE due <= ?1 ORDER BY due LIMIT ?2";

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

/// Returns what falls due at or before `by` in every space, the earliest first, at most `limit`
/// items; a limit past what SQLite's integer holds reads every item.
fn due(connection: &Connection, by: Time, limit: usize) -> Result<Vec<Due>, Error> {
    let by = number(by.0)?;
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let mut statement = connection.prepare(DUE).map_err(fault)?;
    let found = statement
        .query_map(params![by, limit], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(fault)?;
    found
        .map(|row| {
            let (space, id, at) = row.map_err(fault)?;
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
    async fn due(&self, by: Time, limit: usize) -> Result<Vec<Due>, Error> {
        due(&self.connection(), by, limit)
    }
}

#[cfg(test)]
pub(crate) mod tests;
