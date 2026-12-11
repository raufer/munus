// SPDX-License-Identifier: Apache-2.0
//! Where a server keeps its store and its anchor: in memory, gone when it stops; or in the data
//! directory, whose token the leaf has already kept, as the files [`LEDGER`] and [`ANCHOR`].
//!
//! A start on a directory makes or opens the two, and the space, while it holds the lock of the
//! directory's token file ([`Locked`]), so that starts that race on one directory make each once. The anchor is made first, and
//! never again beside a ledger, since an anchor made anew would hide a restore that brought an old
//! store back. A ledger is made only beside an anchor that holds nothing yet: as a draft, moved
//! into place once whole, so that a start killed at any step leaves a ledger whole or none, and
//! the next start removes the draft and makes it again.

use std::fs::File as Opened;
use std::io;
use std::path::Path;

use anchor_file::FileAnchor;
use cli::serve::{FILE, Storage};
use cli::{Error, Unstarted};
use store::{Anchor, Anchored, MemoryAnchor};
use store_embedded::{Embedded, File, Memory};

use super::clock::Hands;

/// The data directory's file that holds the store.
pub const LEDGER: &str = "ledger";

/// The data directory's file that holds the anchor.
pub const ANCHOR: &str = "anchor";

/// Where a ledger is made before it is moved to [`LEDGER`].
const DRAFT: &str = "ledger.draft";

/// What SQLite keeps beside a database's file, which a draft's leaves behind when it is cut short.
const BESIDE: [&str; 2] = ["-wal", "-shm"];

/// Where the store is kept: in memory, or on a file.
#[derive(Debug)]
pub enum Place {
    /// In memory.
    Memory(Memory<Hands>),
    /// On the file [`LEDGER`] of the data directory.
    File(File<Hands>),
}

impl Place {
    /// Returns a handle on the store, a connection of its own.
    pub fn open(&self) -> Result<Embedded<Hands>, store::Error> {
        match self {
            Self::Memory(memory) => memory.open(),
            Self::File(file) => file.open(),
        }
    }
}

/// Returns a store in memory on `hands`, and an anchor in memory.
///
/// # Errors
///
/// [`Unstarted::Unrun`] where SQLite cannot hold a store in memory.
pub fn memory(hands: Hands) -> Result<(Place, MemoryAnchor), Error> {
    let memory = Memory::new("serve", hands).map_err(|_| Error::Unstarted(Unstarted::Unrun))?;
    Ok((Place::Memory(memory), MemoryAnchor::new()))
}

/// Returns why a start on `storage` does not come to listen where its store cannot be opened, and
/// where its space cannot be made or read: in memory, a fault of the program, which no directory
/// named would clear; in a data directory, what that directory holds.
pub const fn unserved(storage: &Storage) -> (Unstarted, Unstarted) {
    match storage {
        Storage::Memory => (Unstarted::Unrun, Unstarted::Unrun),
        Storage::Directory(_) => (Unstarted::Unopened, Unstarted::Unmade),
    }
}

/// The lock of a data directory's token file, held while a start makes or opens what the
/// directory keeps, and given back when it is dropped.
#[derive(Debug)]
pub struct Locked(
    #[expect(
        dead_code,
        reason = "the file is held and never read: its lock lasts while it is open"
    )]
    Opened,
);

/// Returns the store and the anchor kept in `directory`, on `hands`, each made where the
/// directory holds neither, with the directory's lock, which its caller holds until it has made
/// the space.
///
/// # Errors
///
/// [`Unstarted::Unopened`] where the token's file cannot be locked, either cannot be made or
/// opened, a ledger is there with no anchor, or an anchor that holds anything with no ledger.
pub async fn directory(
    directory: &Path,
    hands: Hands,
) -> Result<(Place, FileAnchor, Locked), Error> {
    let lock = Opened::open(directory.join(FILE)).map_err(unopened)?;
    lock.lock().map_err(unopened)?;
    let (ledger, anchor) = (directory.join(LEDGER), directory.join(ANCHOR));
    let anchor = match (anchor.try_exists(), ledger.try_exists()) {
        (Ok(true), _) => FileAnchor::at(&anchor).map_err(unopened)?,
        (Ok(false), Ok(false)) => FileAnchor::new(&anchor).map_err(unopened)?,
        (Ok(false), Ok(true)) | (Err(_), _) | (_, Err(_)) => return Err(unopened(())),
    };
    if !ledger.try_exists().map_err(unopened)? {
        let held = anchor.read().await.map_err(unopened)?;
        if held != Anchored::default() {
            return Err(unopened(()));
        }
        drafted(directory, &hands).map_err(unopened)?;
    }
    let place = File::at(&ledger, hands).map_err(unopened)?;
    Ok((Place::File(place), anchor, Locked(lock)))
}

/// Returns the fault of a start whose data directory's store or anchor was not opened, whatever
/// failed: what to change is the same, another directory.
fn unopened<E>(_: E) -> Error {
    Error::Unstarted(Unstarted::Unopened)
}

/// Makes a new ledger in `directory`, on `hands`: as [`DRAFT`], what a draft cut short left
/// removed first, then moved to [`LEDGER`] once whole, and the directory flushed.
fn drafted(directory: &Path, hands: &Hands) -> io::Result<()> {
    let draft = directory.join(DRAFT);
    for ending in [""].into_iter().chain(BESIDE) {
        let left = directory.join(format!("{DRAFT}{ending}"));
        if left.try_exists()? {
            std::fs::remove_file(left)?;
        }
    }
    drop(File::new(&draft, hands.clone()).map_err(|_| io::Error::from(io::ErrorKind::Other))?);
    std::fs::rename(&draft, directory.join(LEDGER))?;
    Opened::open(directory)?.sync_all()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use cli::Unstarted;
    use cli::serve::Storage;

    use super::unserved;

    /// A store that fails in memory is a fault of the program, and in a data directory what the
    /// directory holds.
    ///
    /// Scenario: the two places a start keeps what it serves: in memory, and in the directory
    /// `kept`.
    ///
    /// Expected behavior:
    /// - in memory, a store not opened and a space not made are each `Unstarted::Unrun`;
    /// - in the directory, they are `Unstarted::Unopened` and `Unstarted::Unmade`.
    #[test]
    fn a_store_that_fails_in_memory_is_a_fault_and_in_a_directory_what_it_holds() {
        let in_memory = unserved(&Storage::Memory);
        let in_a_directory = unserved(&Storage::Directory(PathBuf::from("kept")));

        assert_eq!(in_memory, (Unstarted::Unrun, Unstarted::Unrun));
        assert_eq!(in_a_directory, (Unstarted::Unopened, Unstarted::Unmade));
    }
}
