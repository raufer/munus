// SPDX-License-Identifier: Apache-2.0
//! A handle on a store, a connection of its own, wherever the store is kept; what a store lacks
//! by where it is kept; and the store's time, kept in the database so that every connection and
//! every process on one store shares it.
//!
//! The time is the clock's, held never to run back by the latest time the store gave, which
//! the table `clock` keeps. A call reads that time first, and writes only when the clock is past
//! it: the kernel's time is in seconds, so the store writes its time at most once a second, and
//! never while the clock runs back.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use kernel::shape::ledger::Time;
use rusqlite::Connection;
use store::{Capability, Error, Store};

use crate::fault::fault;
use crate::keys::natural;

/// How long a connection waits for another's lock before it answers that the store is
/// unavailable.
pub(crate) const BUSY: Duration = Duration::from_secs(10);

/// What a store in memory lacks: it keeps nothing past its process, has no replica, and so has
/// nothing a backup could come back into. Each handle is a connection of its own, so it serves
/// several writers.
const IN_MEMORY: &[Capability] = &[
    Capability::Durability,
    Capability::Failover,
    Capability::Backup,
];

/// What a store on a file lacks: it has no replica, and its backup is not built. Every commit is
/// flushed to the file before it is answered, and each handle is a connection of its own, so it
/// keeps what it commits and serves several writers.
const ON_A_FILE: &[Capability] = &[Capability::Failover, Capability::Backup];

/// Names the source of the store's time: the host's clock, or a test's.
///
/// # Examples
///
/// ```
/// use kernel::shape::ledger::Time;
/// use munus_store_embedded::Clock;
///
/// struct Noon;
///
/// impl Clock for Noon {
///     fn now(&self) -> Time {
///         Time(43_200)
///     }
/// }
///
/// assert_eq!(Noon.now(), Time(43_200));
/// ```
pub trait Clock: Send + Sync + 'static {
    /// Returns the time as the source reads it, which may run back; the store holds its own time
    /// never to.
    fn now(&self) -> Time;
}

/// Names where a store is kept, and so what it lacks.
#[derive(Debug)]
pub(crate) enum Kept {
    /// In memory, with the keeper: a connection held and never read, which keeps the database
    /// while the place or any handle on it stands.
    Memory(
        #[expect(
            dead_code,
            reason = "the keeper is held and never read: the database lives while it is open"
        )]
        Mutex<Connection>,
    ),
    /// On a file.
    File,
}

/// Holds what a place and every handle on it share: where the store is kept, and the clock.
#[derive(Debug)]
pub(crate) struct Shared<C> {
    /// Where the store is kept.
    pub(crate) kept: Kept,
    /// The source of time.
    pub(crate) clock: C,
}

/// Holds one connection to an embedded store, and serves the port's groups through it.
#[derive(Debug)]
pub struct Embedded<C> {
    /// What the handle shares with its place.
    shared: Arc<Shared<C>>,
    /// The handle's own connection.
    connection: Mutex<Connection>,
}

impl<C: Clock> Embedded<C> {
    /// Returns a handle on the store `shared` keeps, through a connection its place opened.
    pub(crate) fn on(shared: &Arc<Shared<C>>, connection: Connection) -> Self {
        Self {
            shared: Arc::clone(shared),
            connection: Mutex::new(connection),
        }
    }

    /// Returns the handle's connection, for one call.
    pub(crate) fn connection(&self) -> MutexGuard<'_, Connection> {
        // A call that panicked dropped its transaction, which rolled back: the connection is
        // whole.
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns the store's time: the clock's, or the latest the store gave where the clock ran
    /// back, kept in the database.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the clock reads a time not below 2^63, which no store's
    /// integer holds and no clock reaches, or when SQLite fails.
    pub(crate) fn now(&self) -> Result<Time, Error> {
        let now = i64::try_from(self.shared.clock.now().0).map_err(|_| Error::Unavailable)?;
        let connection = self.connection();
        let latest: i64 = connection
            .query_row("SELECT latest FROM clock", [], |row| row.get(0))
            .map_err(fault)?;
        if now <= latest {
            return natural(latest).map(Time);
        }
        let latest: i64 = connection
            .query_row(
                "UPDATE clock SET latest = max(latest, ?1) RETURNING latest",
                [now],
                |row| row.get(0),
            )
            .map_err(fault)?;
        natural(latest).map(Time)
    }
}

impl<C> Store for Embedded<C> {
    fn lacks(&self) -> &[Capability] {
        match &self.shared.kept {
            Kept::Memory(_) => IN_MEMORY,
            Kept::File => ON_A_FILE,
        }
    }
}
