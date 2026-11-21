// SPDX-License-Identifier: Apache-2.0
//! The kill tests' factory: places on files in a folder of the test's own, each connection on a
//! place opened as every store's or by an opener of the pair, and children that are this test
//! binary running the test named.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use rusqlite::{Connection, OpenFlags};
use store::Error;
use store_suite::Factory;
use store_suite::kills::{Acknowledges, Ends};

use super::running::{Holds, Reached, Running, Watched};
use super::{ACKNOWLEDGES, PLACE, Still, drive};
use crate::file::Opener;
use crate::scratch::Scratch;
use crate::{Embedded, File};

/// Names how a place's connections are opened: as every store's, or by an opener of the pair,
/// whose children hold inside a step.
#[derive(Clone, Copy, Debug)]
pub(super) enum Opened {
    /// By [`File::at`], as every store's.
    Shipped,
    /// By the opener given, each child held inside its fourth step: a half of the pair.
    Held(Opener),
}

impl Opened {
    /// Returns whether a child of a place opened so holds inside a step.
    pub(super) const fn holds(self) -> Holds {
        match self {
            Self::Shipped => Holds::Never,
            Self::Held(_) => Holds::InsideAStep,
        }
    }
}

/// A place on a file of the factory's folder.
pub(super) struct Place {
    /// The file's path.
    pub(super) path: PathBuf,
    /// The store made on it.
    file: File<Still>,
}

/// A factory of places on files in a folder of the test's own, whose children are this binary
/// running the test named.
pub(super) struct Files {
    /// The folder the places are made in.
    scratch: Scratch,
    /// How many places it made.
    made: AtomicU64,
    /// How each connection on a place is opened.
    opened: Opened,
    /// The exact name of the test a child runs.
    test: &'static str,
    /// What each child's hold reached, in the order the children held.
    reached: Arc<Mutex<Vec<Reached>>>,
}

impl Files {
    /// Returns a factory of places opened as `opened`, whose children run the test named.
    pub(super) fn new(test: &'static str, opened: Opened) -> Self {
        Self {
            scratch: Scratch::new(test.trim_start_matches("kills::")),
            made: AtomicU64::new(0),
            opened,
            test,
            reached: Arc::default(),
        }
    }

    /// Returns what each child's hold reached so far, in the order the children held.
    pub(super) fn reached(&self) -> Vec<Reached> {
        self.reached
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Returns a handle on the store at `path`, opened as `opened` says.
pub(super) fn handle(path: &Path, opened: Opened) -> Result<Embedded<Still>, Error> {
    match opened {
        Opened::Shipped => File::at(path, Still)?.open(),
        Opened::Held(by) => File::by(path, by, Still)?.open(),
    }
}

impl Factory for Files {
    type Place = Place;
    type Opened = Embedded<Still>;

    fn place(&self) -> impl Future<Output = Result<Place, Error>> + Send {
        let made = self.made.fetch_add(1, Ordering::SeqCst);
        let path = self.scratch.path(&format!("{made}.db"));
        let place = File::new(&path, Still).map(|file| Place { path, file });
        std::future::ready(place)
    }

    fn open(&self, place: &Place) -> impl Future<Output = Result<Self::Opened, Error>> + Send {
        std::future::ready(match self.opened {
            Opened::Shipped => place.file.open(),
            Opened::Held(_) => handle(&place.path, self.opened),
        })
    }

    fn apart<T, W>(&self, work: W) -> impl Future<Output = T> + Send
    where
        T: Send + 'static,
        W: Future<Output = T> + Send + 'static,
    {
        let running = thread::spawn(move || drive(work));
        async move { running.join().unwrap() }
    }
}

impl Ends for Files {
    type Child = Running;

    fn start(
        &self,
        place: &Place,
        acknowledges: Acknowledges,
    ) -> impl Future<Output = Result<Running, Error>> + Send {
        let when = match acknowledges {
            Acknowledges::AfterTheCommit => "after",
            Acknowledges::BeforeTheCommit => "before",
        };
        let started = std::env::current_exe().and_then(|binary| {
            Command::new(binary)
                .args(["--exact", self.test, "--nocapture"])
                .env(PLACE, &place.path)
                .env(ACKNOWLEDGES, when)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
        });
        let watched = Watched {
            place: place.path.clone(),
            reached: Arc::clone(&self.reached),
        };
        let running = started.map(|process| Running::new(process, self.opened.holds(), watched));
        std::future::ready(running.map_err(|_| Error::Unavailable))
    }

    fn sound(&self, place: &Place) -> impl Future<Output = Result<(), Error>> + Send {
        let checked = Connection::open_with_flags(
            &place.path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .and_then(|connection| {
            connection.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
        });
        std::future::ready(match checked {
            Ok(said) if said == "ok" => Ok(()),
            Ok(_) | Err(_) => Err(Error::Unreadable),
        })
    }
}
