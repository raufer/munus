// SPDX-License-Identifier: Apache-2.0
//! What the tests hand the suite for the store on a file: places on files in the build's folder
//! for tests' temporary files, each removed with its log once the clause drops it, with the
//! clock that runs back on every read and the work run at once that the places in memory have.

use std::future::ready;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use munus_store_embedded::{Embedded, File};
use store::Error;
use store_suite::Factory;

use crate::factory::{Backward, PATIENCE, apart};

/// Returns a path of the build's folder for tests' temporary files, apart from every other
/// process's.
pub fn path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("store-embedded-{}-{name}", std::process::id()))
}

/// Removes a store's file and the files of its log, where they are.
pub fn remove(path: &std::path::Path) {
    for end in ["", "-wal", "-shm"] {
        // A file never made, or removed already, is gone as asked.
        let _ = std::fs::remove_file(format!("{}{end}", path.display()));
    }
}

/// A store on a file, removed with its log when it is dropped.
pub struct Placed {
    /// The store.
    pub file: File<Backward>,
    /// Its file's path.
    pub path: PathBuf,
}

impl Drop for Placed {
    fn drop(&mut self) {
        remove(&self.path);
    }
}

/// A factory of places on files, each named by the factory's word and a count.
pub struct Files {
    /// The word that opens each file's name, one for each test.
    word: String,
    /// How many places it made.
    made: AtomicU64,
}

impl Files {
    /// Returns a factory whose files' names open with `word`.
    pub fn named(word: impl Into<String>) -> Self {
        Self {
            word: word.into(),
            made: AtomicU64::new(0),
        }
    }
}

impl Factory for Files {
    type Place = Placed;
    type Opened = Embedded<Backward>;

    fn place(&self) -> impl Future<Output = Result<Placed, Error>> + Send {
        let made = self.made.fetch_add(1, Ordering::SeqCst);
        let path = path(&format!("{}-{made}.db", self.word));
        remove(&path);
        ready(
            File::new(&path, Backward::default())
                .map(|file| Placed { file, path })
                .map_err(Error::from),
        )
    }

    fn open(&self, place: &Placed) -> impl Future<Output = Result<Self::Opened, Error>> + Send {
        ready(place.file.open())
    }

    fn apart<T, W>(&self, work: W) -> impl Future<Output = T> + Send
    where
        T: Send + 'static,
        W: Future<Output = T> + Send + 'static,
    {
        apart(work)
    }

    fn patience(&self) -> u64 {
        PATIENCE
    }
}
