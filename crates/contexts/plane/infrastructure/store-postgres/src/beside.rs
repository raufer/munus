// SPDX-License-Identifier: Apache-2.0
//! What a store on Postgres keeps beside the ledger, which takes no revision: a signal's last
//! value, a refusal's count and the last time the plane could admit anything (§1.3; §9, clause
//! 7).
//!
//! Every call is one statement, which commits alone and holds no transaction open past it. A keep
//! puts the value in place of the one before whatever its time and, where the value states a due
//! time, moves the due time of the fact it names in the same statement, only where the fact has a
//! due time, its last step is at or before the bookmark the signal was decided at, and that
//! bookmark names an entry the space holds. A count inserts its first refusal or adds one to it in
//! the statement that returns the count, so that writers at once lose none and count none twice.
//! Each number named is held below 2^63 before any statement.

use kernel::shape::ledger::{Bookmark, Id, Signal, Space, Time};
use kernel::shape::machine::Refusal;
use kernel::shape::parties::Author;
use store::kept::keys::{self, natural, number};
use store::{Beside, Error, Kept};
use tokio_postgres::Row;
use tokio_postgres::types::{ToSql, Type};

use crate::Postgres;
use crate::fault::{column, fault};

/// Keeps a signal's value, and moves the due time of the fact it names where it may.
pub(crate) const KEEP: &str = "WITH kept AS (
        INSERT INTO {s}.signal (space, signal, about, at, value, due)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (space, signal, about) DO UPDATE SET at = excluded.at,
            value = excluded.value, due = excluded.due
    )
    UPDATE {s}.fact SET due = $6
    WHERE $6 IS NOT NULL AND space = $1 AND id = $3 AND due IS NOT NULL
        AND ((SELECT generation FROM {s}.entry
                WHERE entry.space = $1 AND entry.revision = fact.revision), fact.revision)
            <= ($7, $8)
        AND EXISTS (SELECT 1 FROM {s}.entry
            WHERE entry.space = $1 AND entry.revision = $8 AND entry.generation = $7)";

/// A signal's last value.
const SIGNAL: &str = "SELECT at, value, due FROM {s}.signal
    WHERE space = $1 AND signal = $2 AND about = $3";

/// Counts a refusal, and answers the count after.
const COUNT: &str =
    "INSERT INTO {s}.refusal (space, code, rule, author, count) VALUES ($1, $2, $3, $4, 1)
    ON CONFLICT (space, code, rule, author) DO UPDATE SET count = refusal.count + 1
    RETURNING count";

/// Keeps the last time the plane could admit anything, in place of the one before.
const KEEP_LAST_ABLE: &str = "INSERT INTO {s}.last_able (space, at) VALUES ($1, $2)
    ON CONFLICT (space) DO UPDATE SET at = excluded.at";

/// The last time the plane could admit anything.
const LAST_ABLE: &str = "SELECT at FROM {s}.last_able WHERE space = $1";

impl Beside for Postgres {
    async fn keep(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
        kept: Kept,
        decided: Bookmark,
    ) -> Result<(), Error> {
        let Kept { at, value, due } = kept;
        let (at, due) = (number(at.0)?, due.map(|due| number(due.0)).transpose()?);
        let (generation, revision) = (number(decided.generation.0)?, number(decided.revision.0)?);
        let [space, signal, about] = named(space, signal, about);
        let parameters: [(&(dyn ToSql + Sync), Type); 8] = [
            (&space, Type::BYTEA),
            (&signal, Type::BYTEA),
            (&about, Type::BYTEA),
            (&at, Type::INT8),
            (&value, Type::BYTEA),
            (&due, Type::INT8),
            (&generation, Type::INT8),
            (&revision, Type::INT8),
        ];
        self.statement(KEEP, &parameters).await
    }

    async fn signal(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
    ) -> Result<Option<Kept>, Error> {
        let [space, signal, about] = named(space, signal, about);
        let parameters: [(&(dyn ToSql + Sync), Type); 3] = [
            (&space, Type::BYTEA),
            (&signal, Type::BYTEA),
            (&about, Type::BYTEA),
        ];
        let Some(row) = self.row(SIGNAL, &parameters).await? else {
            return Ok(None);
        };
        let due: Option<i64> = column(&row, 2)?;
        Ok(Some(Kept {
            at: Time(natural(column(&row, 0)?)?),
            value: column(&row, 1)?,
            due: due.map(natural).transpose()?.map(Time),
        }))
    }

    async fn count(&self, space: &Space, refusal: &Refusal, author: &Author) -> Result<u64, Error> {
        let keyed = [
            keys::space(space).as_bytes().to_vec(),
            refusal.code.0.as_bytes().to_vec(),
            keys::rule(refusal.rule.as_ref()).into_bytes(),
            keys::author(author).into_bytes(),
        ];
        let parameters = keyed
            .each_ref()
            .map(|key| (key as &(dyn ToSql + Sync), Type::BYTEA));
        let counted = self.row(COUNT, &parameters).await?;
        natural(column(&counted.ok_or(Error::Unreadable)?, 0)?)
    }

    async fn keep_last_able(&self, space: &Space, at: Time) -> Result<(), Error> {
        let at = number(at.0)?;
        let space = keys::space(space).as_bytes();
        self.statement(KEEP_LAST_ABLE, &[(&space, Type::BYTEA), (&at, Type::INT8)])
            .await
    }

    async fn last_able(&self, space: &Space) -> Result<Option<Time>, Error> {
        let space = keys::space(space).as_bytes();
        let found = self.row(LAST_ABLE, &[(&space, Type::BYTEA)]).await?;
        found
            .map(|row| natural(column(&row, 0)?).map(Time))
            .transpose()
    }
}

/// Returns a signal's keys as the statements take them: its space, its word and what it names.
fn named(space: &Space, signal: Signal, about: &Id) -> [Vec<u8>; 3] {
    [
        keys::space(space).as_bytes().to_vec(),
        keys::signal(signal).as_bytes().to_vec(),
        about.0.as_bytes().to_vec(),
    ]
}

impl Postgres {
    /// Runs one statement of the template given, which commits alone.
    async fn statement(
        &self,
        template: &str,
        parameters: &[(&(dyn ToSql + Sync), Type)],
    ) -> Result<(), Error> {
        let text = self.sql(template);
        let client = self.client().await?;
        client
            .execute_typed(&text, parameters)
            .await
            .map(drop)
            .map_err(fault)
    }

    /// Returns the one row, or none, that a statement of the template given answers.
    async fn row(
        &self,
        template: &str,
        parameters: &[(&(dyn ToSql + Sync), Type)],
    ) -> Result<Option<Row>, Error> {
        let text = self.sql(template);
        let client = self.client().await?;
        client
            .query_typed_opt(&text, parameters)
            .await
            .map_err(fault)
    }
}
