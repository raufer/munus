// SPDX-License-Identifier: Apache-2.0
//! The place: a schema of a database the store is given, the opening of a store in it, and the
//! connections of the handles opened on it.
//!
//! [`Schema::new`] makes the store in a schema that holds nothing but, at most, the store's own
//! table `version`. It makes that table where it is not there, by a statement of its own; where
//! another opening makes it at the same moment, the second's `CREATE TABLE IF NOT EXISTS` answers a
//! unique violation (23505) once the first's commits, and is made again, once. Then, in one
//! transaction, it takes `ACCESS EXCLUSIVE` on the table, reads it, and applies every migration and
//! writes the version only where it holds none, so that of two openings at once the second waits
//! on the lock and then finds the store made. It makes no schema, database, role or extension.
//! [`Schema::at`] opens a store made before, at the version the store reads.
//!
//! Every connection, the opening's and each handle's, reads back the settings a commit's
//! durability rests on before it is used (`unopened`), and a handle's reads the schema's version
//! too. Each connection's task runs on the Tokio runtime the place was opened in. A connection
//! takes no setting of its own and prepares no statement, so a transaction pooler may stand
//! between the store and the server.

use std::str::FromStr;
use std::sync::Arc;

use store::Error;
use tokio::runtime::Handle;
use tokio::sync::Mutex;
use tokio_postgres::error::SqlState;
use tokio_postgres::types::{ToSql, Type};
use tokio_postgres::{Client, Config, NoTls, Row};

use crate::Postgres;
use crate::fault::{column, fault};
use crate::flight::{Open, Sent, all};
use crate::handle::Shared;
use crate::migration::{MIGRATIONS, VERSION, quoted, version, written};
use crate::unopened::{Settings, Unopened, settled};

/// The settings a commit's durability rests on, as the connection answers them.
const SETTINGS: &str = "SELECT current_setting('server_version_num')::bigint,
    current_setting('fsync'), current_setting('synchronous_commit'),
    current_setting('full_page_writes')";

/// Whether the database holds the schema, and the first thing it holds but the store's table
/// `version`, its key and its types, by its kind and name.
const HELD: &str = "SELECT
    EXISTS (SELECT 1 FROM pg_catalog.pg_namespace WHERE nspname = $1),
    (SELECT held.kind || ' `' || held.name || '`' FROM (
        SELECT 1 AS rank, 'the relation' AS kind, class.relname::text AS name
            FROM pg_catalog.pg_class AS class JOIN pg_catalog.pg_namespace AS named
                ON named.oid = class.relnamespace WHERE named.nspname = $1
                AND class.relname NOT IN ('version', 'version_pkey')
        UNION ALL SELECT 2, 'the function', proc.proname::text
            FROM pg_catalog.pg_proc AS proc JOIN pg_catalog.pg_namespace AS named
                ON named.oid = proc.pronamespace WHERE named.nspname = $1
        UNION ALL SELECT 3, 'the type', kind.typname::text
            FROM pg_catalog.pg_type AS kind JOIN pg_catalog.pg_namespace AS named
                ON named.oid = kind.typnamespace WHERE named.nspname = $1
                AND kind.typname NOT IN ('version', '_version')
    ) AS held ORDER BY held.rank, held.name LIMIT 1)";

/// The schema's version, as its table keeps it.
const READ_VERSION: &str = "SELECT version FROM {s}.version";

/// The opening of the migration's transaction: fixed text, no value in it.
const BEGIN: &str = "BEGIN ISOLATION LEVEL READ COMMITTED";

/// Takes the table `version` for the migration's transaction alone.
const LOCK: &str = "LOCK TABLE {s}.version IN ACCESS EXCLUSIVE MODE";

/// Writes the version the migrations reached.
const WRITE_VERSION: &str = "INSERT INTO {s}.version (one, version) VALUES (1, $1)";

/// How many times the table `version` is made where another opening made it at the same
/// moment.
const ATTEMPTS: u32 = 2;

/// Holds a store kept in a schema of a database, which handles are opened on.
///
/// # Examples
///
/// ```no_run
/// use munus_store_postgres::Schema;
///
/// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
/// let url = "postgresql://munus@127.0.0.1:5432/munus";
/// let made = Schema::new(url, "ledger").await?;
/// let store = made.open().await?;
/// let again = Schema::at(url, "ledger").await?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
pub struct Schema {
    /// What the place shares with its handles.
    shared: Arc<Shared>,
}

impl Schema {
    /// Returns a new store in the schema `schema` of the database `url` names, which holds
    /// nothing: it makes the store's tables there.
    ///
    /// # Errors
    ///
    /// [`Unopened::Runtime`] outside a Tokio runtime; [`Unopened::Store`] when the server is not
    /// reached or a statement fails, `url` included where it names no database; a setting's own
    /// member when one is not what the store needs; [`Unopened::Missing`] when the database holds
    /// no such schema; [`Unopened::Holds`] when the schema holds anything, a store among them.
    pub async fn new(url: &str, schema: &str) -> Result<Self, Unopened> {
        let shared = shared(url, schema)?;
        let client = connect(&shared).await?;
        let held = client
            .query_typed_one(HELD, &[(&schema, Type::TEXT)])
            .await
            .map_err(|failure| Unopened::Store(fault(failure)))?;
        let (exists, found): (bool, Option<String>) = (opened(&held, 0)?, opened(&held, 1)?);
        if !exists {
            return Err(Unopened::Missing {
                schema: schema.to_owned(),
            });
        }
        if let Some(found) = found {
            return Err(Unopened::Holds {
                schema: schema.to_owned(),
                found,
            });
        }
        made(&client, &shared).await?;
        Ok(Self {
            shared: Arc::new(shared),
        })
    }

    /// Returns a store made before in the schema `schema` of the database `url` names, which
    /// handles of other processes may hold at once.
    ///
    /// # Errors
    ///
    /// [`Unopened::Runtime`] outside a Tokio runtime; [`Unopened::Store`] when the server is not
    /// reached or a statement fails; a setting's own member when one is not what the store needs;
    /// [`Unopened::Missing`] when the database holds no such schema; [`Unopened::Unmade`] when the
    /// schema holds no store; [`Unopened::Version`] when it holds one at another version.
    pub async fn at(url: &str, schema: &str) -> Result<Self, Unopened> {
        let shared = shared(url, schema)?;
        drop(handle(&shared).await?);
        Ok(Self {
            shared: Arc::new(shared),
        })
    }

    /// Returns a handle on the store, a connection of its own, its settings and the schema's
    /// version read back.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the server is not reached or a setting is not what the store
    /// needs; [`Error::Unreadable`] when the schema holds no store, or one at another version.
    pub async fn open(&self) -> Result<Postgres, Error> {
        let client = handle(&self.shared).await?;
        Ok(Postgres::on(Arc::clone(&self.shared), Mutex::new(client)))
    }

    /// Returns a handle on a store made before, as [`Schema::at`] and then [`Schema::open`] give
    /// one, through the one connection that opens it: the opening of a child of the kill harness,
    /// which starts again at every kill.
    #[cfg(test)]
    pub(crate) async fn opened(url: &str, schema: &str) -> Result<Postgres, Unopened> {
        let shared = Arc::new(shared(url, schema)?);
        let client = handle(&shared).await?;
        Ok(Postgres::on(shared, Mutex::new(client)))
    }
}

/// Returns what a place shares, for the database `url` names and the schema given, on the
/// runtime the caller runs on.
fn shared(url: &str, schema: &str) -> Result<Shared, Unopened> {
    let runtime = Handle::try_current().map_err(|_| Unopened::Runtime)?;
    let config = Config::from_str(url).map_err(|failure| Unopened::Store(fault(failure)))?;
    Ok(Shared {
        config,
        name: schema.to_owned(),
        quoted: quoted(schema),
        runtime,
    })
}

/// Returns a connection to the database, its task running on the place's runtime, once its
/// settings are read back as the store needs them.
async fn connect(shared: &Shared) -> Result<Client, Unopened> {
    let (client, connection) = shared
        .config
        .connect(NoTls)
        .await
        .map_err(|failure| Unopened::Store(fault(failure)))?;
    drop(shared.runtime.spawn(async move {
        // The connection ends when its client is dropped, or with the failure that ends it,
        // which each call of the client answers in its place.
        drop(connection.await);
    }));
    let found = client
        .query_typed_one(SETTINGS, &[])
        .await
        .map_err(|failure| Unopened::Store(fault(failure)))?;
    settled(Settings {
        server: opened(&found, 0)?,
        fsync: opened(&found, 1)?,
        synchronous_commit: opened(&found, 2)?,
        full_page_writes: opened(&found, 3)?,
    })?;
    Ok(client)
}

/// Returns a handle's connection once the schema's version is read back as the one the store
/// reads.
async fn handle(shared: &Shared) -> Result<Client, Unopened> {
    let client = connect(shared).await?;
    let read = client
        .query_typed_opt(&written(READ_VERSION, &shared.quoted), &[])
        .await;
    let holds: Option<i64> = match read {
        Ok(Some(row)) => Some(opened(&row, 0)?),
        Ok(None) => None,
        Err(failure) if failure.code() == Some(&SqlState::UNDEFINED_TABLE) => {
            return Err(unmade(&client, shared).await);
        }
        Err(failure) => return Err(Unopened::Store(fault(failure))),
    };
    match holds {
        None => Err(Unopened::Unmade {
            schema: shared.name.clone(),
        }),
        Some(holds) if holds != version() => Err(Unopened::Version {
            holds,
            reads: version(),
        }),
        Some(_) => Ok(client),
    }
}

/// Returns why a schema whose table `version` was not found holds no store: the database holds
/// no such schema, or it holds no store.
async fn unmade(client: &Client, shared: &Shared) -> Unopened {
    let named: [(&(dyn ToSql + Sync), Type); 1] = [(&shared.name, Type::TEXT)];
    match client.query_typed_one(HELD, &named).await {
        Ok(row) => match opened::<bool>(&row, 0) {
            Ok(true) => Unopened::Unmade {
                schema: shared.name.clone(),
            },
            Ok(false) => Unopened::Missing {
                schema: shared.name.clone(),
            },
            Err(refused) => refused,
        },
        Err(failure) => Unopened::Store(fault(failure)),
    }
}

/// Makes the store's tables in a schema that holds nothing but the table `version`: makes that
/// table where it is not there, once more where another opening made it at the same moment, then
/// migrates under its lock.
async fn made(client: &Client, shared: &Shared) -> Result<(), Unopened> {
    let table = written(VERSION, &shared.quoted);
    let mut attempt = 1;
    loop {
        match client.execute_typed(&table, &[]).await {
            Ok(_) => break,
            Err(failure)
                if attempt < ATTEMPTS && failure.code() == Some(&SqlState::UNIQUE_VIOLATION) =>
            {
                attempt += 1;
            }
            Err(failure) => return Err(Unopened::Store(fault(failure))),
        }
    }
    migrated(client, shared).await
}

/// Makes the store's tables in one transaction of two flights: the table `version` locked and
/// read; then, where it holds no version, every migration and the version, and `COMMIT`. Of two
/// openings at once, the second waits on the lock, and then finds the store made.
async fn migrated(client: &Client, shared: &Shared) -> Result<(), Unopened> {
    let refused = |failure| Unopened::Store(fault(failure));
    let mut open = Open::on(client);
    let lock = written(LOCK, &shared.quoted);
    let read = written(READ_VERSION, &shared.quoted);
    let begun: Vec<Sent<'_, Result<Vec<Row>, tokio_postgres::Error>>> = vec![
        Box::pin(async { client.batch_execute(BEGIN).await.map(|()| Vec::new()) }),
        Box::pin(client.query_typed(&lock, &[])),
        Box::pin(client.query_typed(&read, &[])),
    ];
    let mut answers: Vec<Vec<Row>> = all(begun)
        .await
        .into_iter()
        .collect::<Result<_, _>>()
        .map_err(refused)?;
    let versions = answers.pop().unwrap_or_default();
    if let Some(row) = versions.first() {
        let holds: i64 = opened(row, 0)?;
        client.batch_execute("ROLLBACK").await.map_err(refused)?;
        open.ended();
        return Err(Unopened::Holds {
            schema: shared.name.clone(),
            found: format!("a store at version {holds}"),
        });
    }
    let statements: Vec<String> = MIGRATIONS
        .iter()
        .flat_map(|migration| migration.iter())
        .map(|statement| written(statement, &shared.quoted))
        .collect();
    let at = version();
    let versioned = written(WRITE_VERSION, &shared.quoted);
    let reached: [(&(dyn ToSql + Sync), Type); 1] = [(&at, Type::INT8)];
    let mut flight: Vec<Sent<'_, Result<u64, tokio_postgres::Error>>> = statements
        .iter()
        .map(|statement| -> Sent<'_, _> { Box::pin(client.execute_typed(statement, &[])) })
        .collect();
    flight.push(Box::pin(client.execute_typed(&versioned, &reached)));
    flight.push(Box::pin(async {
        client.batch_execute("COMMIT").await.map(|()| 0)
    }));
    let answers = all(flight).await;
    open.ended();
    answers
        .into_iter()
        .find_map(Result::err)
        .map_or(Ok(()), |failure| Err(refused(failure)))
}

/// Returns the value of a row's column the opening reads, or the store's answer where it does
/// not read back.
fn opened<'a, T: tokio_postgres::types::FromSql<'a>>(
    row: &'a Row,
    at: usize,
) -> Result<T, Unopened> {
    column(row, at).map_err(Unopened::Store)
}
