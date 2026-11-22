// SPDX-License-Identifier: Apache-2.0
//! The kill tests' factory: places that are each a schema of the tests' database holding a new
//! store, one connection the factory keeps for its checks, and children that are this test binary
//! running the test named.

use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use store::Error;
use store_suite::Factory;
use store_suite::kills::{Acknowledges, Ends};
use tokio::sync::OnceCell;
use tokio_postgres::Client;

use super::running::{Holds, Probed, Running, Watched};
use super::{ACKNOWLEDGES, PLACE};
use crate::scratch::{connected, made, named, quoted};
use crate::{Postgres, Schema};

/// What a store holds whole after a kill, in one statement: each space's head names its last
/// entry, at its generation and time, and no entry is past it; each entry has its content and its
/// space a head; each fact's last step is an entry. It counts what breaks any of these.
const SOUND: &str = "SELECT
    (SELECT count(*) FROM {s}.head WHERE NOT EXISTS (SELECT 1 FROM {s}.entry
            WHERE entry.space = head.space AND entry.revision = head.revision
                AND entry.generation = head.generation AND entry.time = head.time)
        OR EXISTS (SELECT 1 FROM {s}.entry
            WHERE entry.space = head.space AND entry.revision > head.revision))
    + (SELECT count(*) FROM {s}.entry WHERE NOT EXISTS (SELECT 1 FROM {s}.content
            WHERE content.space = entry.space AND content.revision = entry.revision)
        OR NOT EXISTS (SELECT 1 FROM {s}.head WHERE head.space = entry.space))
    + (SELECT count(*) FROM {s}.fact WHERE NOT EXISTS (SELECT 1 FROM {s}.entry
            WHERE entry.space = fact.space AND entry.revision = fact.revision))";

/// A place: a store in a schema of its own.
pub(super) struct Place {
    /// The store.
    schema: Schema,
    /// The schema's name, which a child is given.
    name: String,
}

/// A factory of places, each a schema named by its test's word and a count, whose children are
/// this binary running the test named.
pub(super) struct Schemas {
    /// The exact name of the test a child runs.
    test: &'static str,
    /// The word of its places' names, short enough that a schema's name stays within the 63 bytes
    /// of an identifier of Postgres.
    word: &'static str,
    /// How many places it made.
    made: AtomicU64,
    /// Whether its children hold inside a step, and are ended only once they say so.
    holds: Holds,
    /// The connection it keeps, which makes the places and checks them.
    kept: OnceCell<Arc<Client>>,
    /// What each child's hold found, in the order the children held.
    probed: Arc<Mutex<Vec<Probed>>>,
}

impl Schemas {
    /// Returns a factory whose children run the test named and hold as `holds` says, its places
    /// named by `word`.
    pub(super) fn new(test: &'static str, word: &'static str, holds: Holds) -> Self {
        Self {
            test,
            word,
            made: AtomicU64::new(0),
            holds,
            kept: OnceCell::new(),
            probed: Arc::default(),
        }
    }

    /// Returns what each child's hold found so far, in the order the children held.
    pub(super) fn probed(&self) -> Vec<Probed> {
        self.probed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Returns the connection the factory keeps, made at its first use.
    async fn kept(&self) -> Arc<Client> {
        let kept = self
            .kept
            .get_or_init(|| async { Arc::new(connected().await) });
        Arc::clone(kept.await)
    }
}

impl Factory for Schemas {
    type Place = Place;
    type Opened = Postgres;

    fn place(&self) -> impl Future<Output = Result<Place, Error>> + Send {
        let name = named(self.word, self.made.fetch_add(1, Ordering::SeqCst));
        async move {
            let schema = made(&*self.kept().await, &name).await;
            Ok(Place { schema, name })
        }
    }

    fn open(&self, place: &Place) -> impl Future<Output = Result<Postgres, Error>> + Send {
        place.schema.open()
    }

    fn apart<T, W>(&self, work: W) -> impl Future<Output = T> + Send
    where
        T: Send + 'static,
        W: Future<Output = T> + Send + 'static,
    {
        let task = tokio::spawn(work);
        async move { task.await.unwrap() }
    }
}

impl Ends for Schemas {
    type Child = Running;

    fn start(
        &self,
        place: &Place,
        acknowledges: Acknowledges,
    ) -> impl Future<Output = Result<Running, Error>> + Send {
        // jscpd:ignore-start: the kill harness's glue is each store's own, as the embedded store's is, until one crate of tests holds it
        let when = match acknowledges {
            Acknowledges::AfterTheCommit => "after",
            Acknowledges::BeforeTheCommit => "before",
        };
        let started = std::env::current_exe().and_then(|binary| {
            Command::new(binary)
                .args(["--exact", self.test, "--nocapture"])
                .env(PLACE, &place.name)
                .env(ACKNOWLEDGES, when)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
        });
        // jscpd:ignore-end
        let schema = quoted(&place.name);
        async move {
            let process = started.map_err(|_| Error::Unavailable)?;
            let watched = Watched {
                client: self.kept().await,
                schema,
                probed: Arc::clone(&self.probed),
            };
            Ok(Running::new(process, self.holds, watched))
        }
    }

    fn sound(&self, place: &Place) -> impl Future<Output = Result<(), Error>> + Send {
        let text = SOUND.replace("{s}", &quoted(&place.name));
        async move {
            let row = self
                .kept()
                .await
                .query_typed_one(&text, &[])
                .await
                .map_err(|_| Error::Unavailable)?;
            match row.try_get::<_, i64>(0) {
                Ok(0) => Ok(()),
                Ok(_) | Err(_) => Err(Error::Unreadable),
            }
        }
    }
}
