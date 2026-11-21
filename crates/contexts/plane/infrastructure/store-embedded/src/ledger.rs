// SPDX-License-Identifier: Apache-2.0
//! The group of a step on the embedded store: the reads by id, by party and by overlap of
//! regions, and the read of one group of a measure over a window, each in one transaction that
//! gives the era and the head it was read at, as `commit` reads them; the store's time; and the
//! commit, which `commit` holds.
//!
//! A read's first statement fixes what the transaction sees, so the era, the head and the rows
//! it gives are of one revision (§8.3). In memory a read holds a writer's commit until it ends.
//! A read by overlap answers each fact one of whose regions overlaps the region asked, each once,
//! as `cover` finds them. A read by due time answers each fact of the space whose due time has
//! come by the time asked, by `courier`'s statement; a time not below 2^63 is refused before the
//! transaction.
//!
//! The read of one group over a window takes every amount appended to the group, each at the
//! time of its step's last entry and in the order of the steps, and sums them by the kernel's own
//! function, so that what a window holds is said in one place, the kernel's.

use kernel::ledger::measure;
use kernel::shape::ledger::{Grouped, Id, Measure, Space, Time, Window};
use kernel::shape::seats::Region;
use rusqlite::{Connection, Params, TransactionBehavior, params};
use store::{By, Commit, Error, Ledger, Read, Row, Step, Summed};

use crate::commit::{self, era, head};
use crate::fault::fault;
use crate::keys::{self, number};
use crate::{Clock, Embedded};
use crate::{courier, cover};

#[expect(
    clippy::unused_async_trait_impl,
    reason = "the statements run at the first poll and not at the call, so each body is async with nothing to await"
)]
impl<C: Clock> Ledger for Embedded<C> {
    async fn read(&self, space: &Space, by: By) -> Result<Read, Error> {
        read(&mut self.connection(), space, by)
    }

    async fn sum(
        &self,
        space: &Space,
        measure: &Measure,
        group: &[Grouped],
        window: Window,
        now: Time,
    ) -> Result<Summed, Error> {
        sum(&mut self.connection(), space, (measure, group), window, now)
    }

    async fn time(&self) -> Result<Time, Error> {
        self.now()
    }

    async fn commit(&self, step: Step) -> Result<Commit, Error> {
        commit::commit(&mut self.connection(), &step)
    }
}

/// Reads a space by an index, in one transaction, with the era and the head it was read at.
fn read(connection: &mut Connection, space: &Space, by: By) -> Result<Read, Error> {
    let due_by = match &by {
        By::Due(time) => Some(number(time.0)?),
        By::Fact(_) | By::Entry(_) | By::Party(_) | By::Region(_) => None,
    };
    let at = connection
        .transaction_with_behavior(TransactionBehavior::Deferred)
        .map_err(fault)?;
    let era = era(&at)?;
    let head = head(&at, space)?.at;
    let kept = keys::space(space);
    let rows = match by {
        By::Fact(id) => rows(
            &at,
            "SELECT id, written FROM fact WHERE space = ?1 AND id = ?2",
            params![kept, id.0],
        )?,
        By::Entry(id) => rows(
            &at,
            "SELECT id, written FROM entry WHERE space = ?1 AND id = ?2 ORDER BY revision",
            params![kept, id.0],
        )?,
        By::Party(party) => rows(
            &at,
            "SELECT fact.id, fact.written FROM fact_party JOIN fact
                 ON fact.space = fact_party.space AND fact.id = fact_party.fact
             WHERE fact_party.space = ?1 AND fact_party.party = ?2 ORDER BY fact.id",
            params![kept, keys::party(&party)],
        )?,
        By::Region(region) => overlapping(&at, kept, &region)?,
        By::Due(_) => rows(&at, courier::DUE_IN_SPACE, params![kept, due_by])?,
    };
    at.commit().map_err(fault)?;
    Ok(Read { era, head, rows })
}

/// Reads one group of a measure over a window at `now`, in one transaction, with the era and the
/// head it was read at: every amount appended to the group, at its time and in the order of the
/// steps, summed by the kernel's own function.
fn sum(
    connection: &mut Connection,
    space: &Space,
    (named, group): (&Measure, &[Grouped]),
    window: Window,
    now: Time,
) -> Result<Summed, Error> {
    let times = match window {
        Window::Rolling(length) => [now, length, length],
        Window::Fixed { from, to } => [now, from, to],
    };
    for time in times {
        keys::number(time.0)?;
    }
    let at = connection
        .transaction_with_behavior(TransactionBehavior::Deferred)
        .map_err(fault)?;
    let era = era(&at)?;
    let head = head(&at, space)?.at;
    let rows = {
        let mut appended = at
            .prepare(
                "SELECT time, amount FROM appended
                 WHERE space = ?1 AND measure = ?2 AND grouped = ?3 ORDER BY revision, place",
            )
            .map_err(fault)?;
        let found = appended
            .query_map(
                params![keys::space(space), named.name.0, keys::group(group)],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
            )
            .map_err(fault)?;
        found
            .map(|row| {
                let (time, amount) = row.map_err(fault)?;
                Ok((Time(keys::natural(time)?), amount))
            })
            .collect::<Result<Vec<_>, Error>>()?
    };
    at.commit().map_err(fault)?;
    let sum = measure::summed(&rows, window, now);
    Ok(Summed { era, head, sum })
}

/// Returns each fact of the space one of whose regions overlaps `region`, once, in the order of
/// the ids.
fn overlapping(connection: &Connection, space: &str, region: &Region) -> Result<Vec<Row>, Error> {
    let ids = cover::overlapping(connection, space, region)?;
    let mut fact = connection.prepare(cover::FACT).map_err(fault)?;
    ids.iter()
        .map(|id| {
            fact.query_row(params![space, id], |row| {
                Ok(Row {
                    id: Id(row.get(0)?),
                    written: row.get(1)?,
                })
            })
            .map_err(fault)
        })
        .collect()
}

/// Returns the rows a query of ids and what was written of them finds.
fn rows(connection: &Connection, query: &str, keys: impl Params) -> Result<Vec<Row>, Error> {
    let mut statement = connection.prepare(query).map_err(fault)?;
    let found = statement
        .query_map(keys, |row| {
            Ok(Row {
                id: Id(row.get(0)?),
                written: row.get(1)?,
            })
        })
        .map_err(fault)?;
    found.collect::<Result<_, _>>().map_err(fault)
}
