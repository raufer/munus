// SPDX-License-Identifier: Apache-2.0
//! The place in memory: one named database of SQLite's `memdb`, the connection that keeps it for
//! the store's life, the handles opened on it, and the store's time.
//!
//! Two connections that each open `:memory:` get two databases, so the database is opened by
//! name, as `file:/<name>?vfs=memdb`, and every connection on the name shares it. SQLite's
//! shared cache would share it too, but it locks by table and refuses a second writer with a
//! lock error that no busy timeout covers, so it is never used. A database in memory is gone
//! when its last connection closes: the keeper, a connection that [`Memory`] holds and never
//! reads, keeps it while the place or any handle on it stands.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use kernel::shape::ledger::Time;
use rusqlite::{Connection, OpenFlags};
use store::{Capability, Error, Store};

use crate::fault::fault;
use crate::schema;

/// How long a connection waits for another's lock before it answers that the store is
/// unavailable.
const BUSY: Duration = Duration::from_secs(10);

/// What a store in memory lacks: it keeps nothing past its process, has no replica, and so has
/// nothing a backup could come back into. Each handle is a connection of its own, so it serves
/// several writers.
const LACKS: &[Capability] = &[
    Capability::Durability,
    Capability::Failover,
    Capability::Backup,
];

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

/// Holds what a place and every handle on it share: the name, the keeper and the time.
#[derive(Debug)]
struct Shared<C> {
    /// The database's name.
    name: String,
    /// The connection that keeps the database while the place or any handle on it stands.
    #[expect(
        dead_code,
        reason = "the keeper is held and never read: the database lives while it is open"
    )]
    keeper: Mutex<Connection>,
    /// The source of time.
    clock: C,
    /// The latest time the store gave.
    last: Mutex<Time>,
}

/// Holds one store's database in memory under its name, with the connection that keeps it for
/// the store's life.
///
/// # Examples
///
/// ```
/// use std::pin::pin;
/// use std::task::{Context, Poll, Waker};
///
/// use kernel::shape::ledger::{Id, Name, Space, Time};
/// use munus_store_embedded::{Clock, Memory};
/// use store::{By, Ledger};
///
/// struct Noon;
///
/// impl Clock for Noon {
///     fn now(&self) -> Time {
///         Time(43_200)
///     }
/// }
///
/// let place = Memory::new("an example", Noon)?;
/// let store = place.open()?;
/// let space = Space(Name("a".to_owned()));
/// let mut read = pin!(store.read(&space, By::Fact(Id("f".to_owned()))));
/// let Poll::Ready(Ok(found)) = read.as_mut().poll(&mut Context::from_waker(Waker::noop())) else {
///     panic!("a store in memory answers at the first poll");
/// };
/// assert!(found.rows.is_empty());
/// # Ok::<(), store::Error>(())
/// ```
#[derive(Debug)]
pub struct Memory<C> {
    /// What the place shares with its handles.
    shared: Arc<Shared<C>>,
}

impl<C: Clock> Memory<C> {
    /// Returns a new store in memory under `name`, its schema made, holding no ledger.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when SQLite cannot open the database, or when the name already
    /// holds a store: a name is one store's while the store or any handle on it stands.
    pub fn new(name: &str, clock: C) -> Result<Self, Error> {
        let mut keeper = connect(name)?;
        schema::make(&mut keeper)?;
        let shared = Shared {
            name: name.to_owned(),
            keeper: Mutex::new(keeper),
            clock,
            last: Mutex::new(Time(0)),
        };
        Ok(Self {
            shared: Arc::new(shared),
        })
    }

    /// Returns a handle on the store, a connection of its own.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when SQLite cannot open the connection.
    pub fn open(&self) -> Result<Embedded<C>, Error> {
        Ok(Embedded {
            shared: Arc::clone(&self.shared),
            connection: Mutex::new(connect(&self.shared.name)?),
        })
    }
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
    /// Returns the handle's connection, for one call.
    pub(crate) fn connection(&self) -> MutexGuard<'_, Connection> {
        // A call that panicked dropped its transaction, which rolled back: the connection is
        // whole.
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns the store's time: the clock's, or the latest the store gave where the clock ran
    /// back.
    pub(crate) fn now(&self) -> Time {
        let mut last = self
            .shared
            .last
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let now = self.shared.clock.now().max(*last);
        *last = now;
        now
    }
}

impl<C> Store for Embedded<C> {
    fn lacks(&self) -> &[Capability] {
        LACKS
    }
}

/// Returns a connection on the database in memory of the given name, with the settings every
/// connection takes: the busy timeout, and temporary data in memory.
pub(crate) fn connect(name: &str) -> Result<Connection, Error> {
    let uri = format!("file:/{name}?vfs=memdb");
    let connection = Connection::open_with_flags(uri, OpenFlags::default()).map_err(fault)?;
    connection.busy_timeout(BUSY).map_err(fault)?;
    connection
        .pragma_update(None, "temp_store", "MEMORY")
        .map_err(fault)?;
    Ok(connection)
}

#[cfg(test)]
mod tests {
    use super::connect;

    /// A connection keeps its temporary data in memory.
    ///
    /// Scenario: a connection opened on a database in memory, as every connection of the store
    /// is, asked where SQLite keeps its temporary tables and indexes.
    ///
    /// Expected behavior:
    /// - it answers 2, which is SQLite's `MEMORY`.
    #[test]
    fn a_connection_keeps_its_temporary_data_in_memory() {
        let connection = connect("temporary data").unwrap();

        let kept: i64 = connection
            .query_row("PRAGMA temp_store", [], |row| row.get(0))
            .unwrap();

        assert_eq!(kept, 2);
    }
}
