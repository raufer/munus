// SPDX-License-Identifier: Apache-2.0
//! What the courier asks of a store on Postgres: what is due by a time, in every space (§8.2).
//!
//! A fact's one due time is the column `due` of its row, which a step writes with the fact and a
//! keep may move (`beside`). What falls due in every space is one statement, [`DUE`], a search of
//! the third migration's index `fact_due`, which holds only the facts that have a due time, the
//! earliest first and at most the limit asked, against the time asked and never the database's
//! clock. The read by due time in one space is the group of a step's (`ledger`), by the first
//! migration's index `fact_space_due`. `src/courier/tests.rs` holds each statement of the due list
//! to its plan. Nothing reserves an item and nothing expires one: the step that does an item moves
//! or removes its fact's due time.

use kernel::shape::ledger::{Id, Name, Space, Time};
use store::kept::keys::{natural, number};
use store::{Courier, Due, Error};
use tokio_postgres::types::Type;

use crate::Postgres;
use crate::fault::{column, fault, text};

/// What falls due by a time in every space, the earliest first, at most a limit.
pub(crate) const DUE: &str =
    "SELECT space, id, due FROM {s}.fact WHERE due <= $1 ORDER BY due LIMIT $2";

impl Courier for Postgres {
    /// Returns what falls due at or before `by` in every space, the earliest first, at most
    /// `limit` items; a limit past what Postgres's `bigint` holds reads every item.
    async fn due(&self, by: Time, limit: usize) -> Result<Vec<Due>, Error> {
        let by = number(by.0)?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let statement = self.sql(DUE);
        let client = self.client().await;
        let rows = client
            .query_typed(&statement, &[(&by, Type::INT8), (&limit, Type::INT8)])
            .await
            .map_err(fault)?;
        drop(client);
        rows.iter()
            .map(|row| {
                Ok(Due {
                    space: Space(Name(text(column(row, 0)?)?)),
                    about: Id(text(column(row, 1)?)?),
                    at: Time(natural(column(row, 2)?)?),
                })
            })
            .collect()
    }
}

#[cfg(test)]
pub(crate) mod tests;
