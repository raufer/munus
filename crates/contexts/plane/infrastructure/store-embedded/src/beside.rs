// SPDX-License-Identifier: Apache-2.0
//! What the embedded store keeps beside the ledger, which takes no revision: a signal's last
//! value, a refusal's count and the last time the plane could admit anything (§1.3; §9, clause
//! 7).
//!
//! Each call is one statement, in a transaction of its own: a value kept takes the place of the
//! one before whatever its time, and a count inserts its first refusal or adds one to it in the
//! statement that returns the count, so that writers at once lose none and count none twice. A
//! time named is held below 2^63 before any statement.

use kernel::shape::ledger::{Id, Signal, Space, Time};
use kernel::shape::machine::Refusal;
use kernel::shape::parties::Author;
use rusqlite::{OptionalExtension, params};
use store::{Beside, Error, Kept};

use crate::fault::fault;
use crate::keys::{self, natural, number};
use crate::{Clock, Embedded};

#[expect(
    clippy::unused_async_trait_impl,
    reason = "the statements run at the first poll and not at the call, so each body is async with nothing to await"
)]
impl<C: Clock> Beside for Embedded<C> {
    async fn keep(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
        kept: Kept,
    ) -> Result<(), Error> {
        let at = number(kept.at.0)?;
        let due = kept.due.map(|due| number(due.0)).transpose()?;
        self.connection()
            .execute(
                "INSERT INTO signal (space, signal, about, at, value, due)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (space, signal, about) DO UPDATE SET at = excluded.at,
                     value = excluded.value, due = excluded.due",
                params![
                    keys::space(space),
                    keys::signal(signal),
                    about.0,
                    at,
                    kept.value,
                    due
                ],
            )
            .map_err(fault)?;
        Ok(())
    }

    async fn signal(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
    ) -> Result<Option<Kept>, Error> {
        let found: Option<(i64, Vec<u8>, Option<i64>)> = self
            .connection()
            .query_row(
                "SELECT at, value, due FROM signal WHERE space = ?1 AND signal = ?2 AND about = ?3",
                params![keys::space(space), keys::signal(signal), about.0],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(fault)?;
        found
            .map(|(at, value, due)| {
                Ok(Kept {
                    at: Time(natural(at)?),
                    value,
                    due: due.map(natural).transpose()?.map(Time),
                })
            })
            .transpose()
    }

    async fn count(&self, space: &Space, refusal: &Refusal, author: &Author) -> Result<u64, Error> {
        let count: i64 = self
            .connection()
            .query_row(
                "INSERT INTO refusal (space, code, rule, author, count) VALUES (?1, ?2, ?3, ?4, 1)
                 ON CONFLICT (space, code, rule, author) DO UPDATE SET count = count + 1
                 RETURNING count",
                params![
                    keys::space(space),
                    refusal.code.0,
                    keys::rule(refusal.rule.as_ref()),
                    keys::author(author)
                ],
                |row| row.get(0),
            )
            .map_err(fault)?;
        natural(count)
    }

    async fn keep_last_able(&self, space: &Space, at: Time) -> Result<(), Error> {
        let at = number(at.0)?;
        self.connection()
            .execute(
                "INSERT INTO last_able (space, at) VALUES (?1, ?2)
                 ON CONFLICT (space) DO UPDATE SET at = excluded.at",
                params![keys::space(space), at],
            )
            .map_err(fault)?;
        Ok(())
    }

    async fn last_able(&self, space: &Space) -> Result<Option<Time>, Error> {
        let found: Option<i64> = self
            .connection()
            .query_row(
                "SELECT at FROM last_able WHERE space = ?1",
                [keys::space(space)],
                |row| row.get(0),
            )
            .optional()
            .map_err(fault)?;
        found.map(|at| natural(at).map(Time)).transpose()
    }
}
