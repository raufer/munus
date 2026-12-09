// SPDX-License-Identifier: Apache-2.0
//! What the courier asks of a store on Postgres: what is due by a time, in every space (§8.2).
//!
//! A fact's one due time is the column `due` of its row, which a step writes with the fact and a
//! keep may move (`beside`). What falls due in every space is one statement, [`DUE`], a search of
//! the fifth migration's index `fact_due_list`, which holds only the facts that have a due time,
//! in the list's order, at most the limit asked, against the time asked and never the database's
//! clock; [`DUE_AFTER`] reads on after an item by the same index, from the item's place in it. The
//! list's order is of the due time, then the space, then the id, each by its bytes as `bytea`
//! orders them, and the index holds it whole, so that a read gives its items as the index holds
//! them, with no sort, and reads no more of them than it gives, however many facts are due at one
//! time. The read by due time in one space is the group of a step's (`ledger`), by the first
//! migration's index `fact_space_due`. `src/courier/tests.rs` holds each statement of the due list
//! to its plan. Nothing reserves an item and nothing expires one: the step that does an item moves
//! or removes its fact's due time.

use kernel::shape::ledger::{Id, Name, Space, Time};
use store::kept::keys::{self, natural, number};
use store::{Courier, Due, Error};
use tokio_postgres::types::{ToSql, Type};

use crate::Postgres;
use crate::fault::{column, fault, text};

/// What falls due by a time in every space, in the order of due time, space and id, at most a
/// limit.
pub(crate) const DUE: &str =
    "SELECT space, id, due FROM {s}.fact WHERE due <= $1 ORDER BY due, space, id LIMIT $2";

/// What falls due by a time in every space after an item, its due time, space and id, in that
/// order, at most a limit: the row value is the index's own key, so the server begins its search
/// of the index at the item's place in it.
pub(crate) const DUE_AFTER: &str = "SELECT space, id, due FROM {s}.fact
    WHERE due <= $1 AND (due, space, id) > ($3, $4, $5)
    ORDER BY due, space, id LIMIT $2";

impl Courier for Postgres {
    /// Returns what falls due at or before `by` in every space, after `after` where one is given,
    /// in the order of due time, space and id, at most `limit` items; a limit past what
    /// Postgres's `bigint` holds reads every item.
    async fn due(&self, by: Time, after: Option<&Due>, limit: usize) -> Result<Vec<Due>, Error> {
        let by = number(by.0)?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let item = after
            .map(|item| {
                let space = keys::space(&item.space).as_bytes().to_vec();
                Ok::<_, Error>((number(item.at.0)?, space, item.about.0.as_bytes().to_vec()))
            })
            .transpose()?;
        let client = self.client().await;
        let rows = match &item {
            None => {
                let values = [
                    (&by as &(dyn ToSql + Sync), Type::INT8),
                    (&limit, Type::INT8),
                ];
                client.query_typed(&self.sql(DUE), &values).await
            }
            Some((at, space, about)) => {
                let values = [
                    (&by as &(dyn ToSql + Sync), Type::INT8),
                    (&limit, Type::INT8),
                    (at, Type::INT8),
                    (space, Type::BYTEA),
                    (about, Type::BYTEA),
                ];
                client.query_typed(&self.sql(DUE_AFTER), &values).await
            }
        }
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
