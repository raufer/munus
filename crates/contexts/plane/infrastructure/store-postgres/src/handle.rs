// SPDX-License-Identifier: Apache-2.0
//! A handle on a store on Postgres: one connection, held under an asynchronous lock for the
//! length of a call, what the store lacks, and the store's time.
//!
//! The store's time is the database's clock in whole seconds, held never to run back by the
//! latest time the store gave, which the table `clock` keeps: one statement reads the clock,
//! moves the kept time forward where the clock is past it, and answers the later of the two, so
//! that every handle and every process on one store shares it.

use std::sync::Arc;

use kernel::shape::ledger::Time;
use store::kept::keys::natural;
use store::{Capability, Error, Store};
use tokio::runtime::Handle;
use tokio::sync::{Mutex, MutexGuard};
use tokio_postgres::{Client, Config};

use crate::fault::{column, fault};
use crate::migration::written;

/// What a store on Postgres lacks: it starts no era at the promotion of a replica. Every commit is
/// flushed before it is answered, as the settings read back at every connection hold, each handle
/// is a connection of its own, and a backup is the store's own, so it keeps what it commits, serves
/// several writers and gives a backup at one revision.
const LACKS: &[Capability] = &[Capability::Failover];

/// The store's time: the database's clock, or the latest time the store gave where the clock ran
/// back, moved forward in the same statement where the clock is past it.
const TIME: &str = "WITH now AS (
        SELECT floor(extract(epoch FROM clock_timestamp()))::bigint AS at
    ), moved AS (
        UPDATE {s}.clock SET latest = now.at FROM now WHERE clock.latest < now.at RETURNING latest
    )
    SELECT greatest((SELECT latest FROM moved), (SELECT latest FROM {s}.clock), (SELECT at FROM now))";

/// Holds what a place and every handle on it share: how to connect, the schema, and the runtime
/// each connection runs on.
#[derive(Debug)]
pub(crate) struct Shared {
    /// How a connection is made.
    pub(crate) config: Config,
    /// The schema's name, as it was given.
    pub(crate) name: String,
    /// The schema's name as an identifier in a statement's text.
    pub(crate) quoted: String,
    /// The runtime each connection's task runs on.
    pub(crate) runtime: Handle,
}

/// Holds one connection to a store on Postgres, and serves the port's groups of a step and of
/// what takes no revision through it.
#[derive(Debug)]
pub struct Postgres {
    /// What the handle shares with its place.
    shared: Arc<Shared>,
    /// The handle's own connection, held by one call at a time.
    client: Mutex<Client>,
}

impl Postgres {
    /// Returns a handle on the store `shared` keeps, through a connection its place opened.
    pub(crate) const fn on(shared: Arc<Shared>, client: Mutex<Client>) -> Self {
        Self { shared, client }
    }

    /// Returns the handle's connection, for one call.
    pub(crate) async fn client(&self) -> MutexGuard<'_, Client> {
        self.client.lock().await
    }

    /// Returns a statement's text for the handle's schema.
    pub(crate) fn sql(&self, template: &str) -> String {
        written(template, &self.shared.quoted)
    }

    /// Returns the store's time: the database's clock, or the latest the store gave where the
    /// clock ran back.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the server does not answer; [`Error::Unreadable`] when the
    /// time kept is below zero.
    pub(crate) async fn now(&self) -> Result<Time, Error> {
        let client = self.client().await;
        let row = client
            .query_typed_one(&self.sql(TIME), &[])
            .await
            .map_err(fault)?;
        natural(column(&row, 0)?).map(Time)
    }
}

impl Store for Postgres {
    fn lacks(&self) -> &[Capability] {
        LACKS
    }
}
