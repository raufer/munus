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
//!
//! Every step there goes through one value, [`Disk`]. A step that writes and fails for a full
//! volume or quota is [`Unstarted::Full`], whether the step said so or, saying nothing the start
//! can read, the volume says so when asked ([`full`]); the start's own token is the command
//! tree's, which says so too.

mod disk;

use std::fs::File as Opened;
use std::io;
use std::path::Path;

use cli::serve::{FILE, Storage};
use cli::{Error, Unstarted};
pub use disk::{Disk, SystemDisk};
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

/// Returns why a start on `storage` does not come to listen where a step on its store failed with
/// no cause it can read, `step` being that step's own: in memory, a fault of the program, which no
/// directory named would clear; in a data directory, a full volume where `full` says so, and
/// otherwise `step`.
pub fn unserved(storage: &Storage, step: Unstarted, full: impl FnOnce() -> bool) -> Unstarted {
    match storage {
        Storage::Memory => Unstarted::Unrun,
        Storage::Directory(_) if full() => Unstarted::Full,
        Storage::Directory(_) => step,
    }
}

/// Returns whether the volume of `directory`, as `disk` asks it, has no room for what a start
/// keeps there, or this user's quota on it has none.
pub fn full(disk: &impl Disk, directory: &Path) -> bool {
    disk.room(directory)
        .is_err_and(|error| no_room(error.kind()))
}

/// Returns whether `kind` is the system's word for a volume or a quota with no room left.
fn no_room(kind: io::ErrorKind) -> bool {
    matches!(
        kind,
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
    )
}

/// The lock of a data directory's token file, held while a start makes or opens what the
/// directory keeps, and given back when it is dropped; none where a test's disk holds no file.
#[derive(Debug)]
pub struct Locked(
    #[expect(
        dead_code,
        reason = "the file is held and never read: its lock lasts while it is open"
    )]
    pub Option<Opened>,
);

/// Returns the store and the anchor kept in `directory`, on `hands`, each made where the
/// directory holds neither, through `disk`, with the directory's lock, which its caller holds
/// until it has made the space.
///
/// # Errors
///
/// [`Unstarted::Full`] where a step that writes there failed for a full volume or quota, as the
/// step said or, where it said nothing the start can read, as the volume says when asked; and
/// otherwise [`Unstarted::Unopened`], where the token's file cannot be locked, either cannot be
/// made or opened, a ledger is there with no anchor, or an anchor that holds anything with no
/// ledger.
pub async fn directory<D: Disk>(
    disk: &D,
    directory: &Path,
    hands: Hands,
) -> Result<(Place, D::Anchor, Locked), Error> {
    let lock = disk.lock(&directory.join(FILE)).map_err(unopened)?;
    let (ledger, anchor) = (directory.join(LEDGER), directory.join(ANCHOR));
    let written = |said| unwritten(disk, directory, said);
    let anchor = match (disk.holds(&anchor), disk.holds(&ledger)) {
        (Ok(true), _) => disk.anchor_at(&anchor).map_err(unopened)?,
        (Ok(false), Ok(false)) => disk.anchor_made(&anchor).map_err(|_| written(None))?,
        (Ok(false), Ok(true)) | (Err(_), _) | (_, Err(_)) => return Err(unopened(())),
    };
    if !disk.holds(&ledger).map_err(unopened)? {
        let held = anchor.read().await.map_err(unopened)?;
        if held != Anchored::default() {
            return Err(unopened(()));
        }
        drafted(disk, directory, &hands)?;
    }
    let place = disk.ledger_at(&ledger, hands).map_err(|_| written(None))?;
    Ok((place, anchor, lock))
}

/// Returns the fault of a start whose data directory's store or anchor was not opened, whatever
/// failed: what to change is the same, another directory.
fn unopened<E>(_: E) -> Error {
    Error::Unstarted(Unstarted::Unopened)
}

/// Returns the fault of a start whose step that writes in `directory` failed, where the system
/// said `said` of it: a full volume or quota where it said so, or, where it said nothing the
/// start can read, where the volume, asked through `disk`, has no room; otherwise a store or an
/// anchor not opened.
fn unwritten(disk: &impl Disk, directory: &Path, said: Option<io::ErrorKind>) -> Error {
    let no_room_left = said.map_or_else(|| full(disk, directory), no_room);
    Error::Unstarted(if no_room_left {
        Unstarted::Full
    } else {
        Unstarted::Unopened
    })
}

/// Makes a new ledger in `directory`, on `hands`, through `disk`: as [`DRAFT`], what a draft cut
/// short left removed first, then moved to [`LEDGER`] once whole, and the directory flushed.
///
/// # Errors
///
/// As [`directory`] fails.
fn drafted(disk: &impl Disk, directory: &Path, hands: &Hands) -> Result<(), Error> {
    let draft = directory.join(DRAFT);
    for ending in [""].into_iter().chain(BESIDE) {
        let left = directory.join(format!("{DRAFT}{ending}"));
        if disk.holds(&left).map_err(unopened)? {
            disk.remove(&left).map_err(unopened)?;
        }
    }
    let written = |said| unwritten(disk, directory, said);
    disk.ledger_made(&draft, hands).map_err(|_| written(None))?;
    disk.moved(&draft, &directory.join(LEDGER))
        .map_err(|error| written(Some(error.kind())))?;
    disk.flushed(directory)
        .map_err(|error| written(Some(error.kind())))
}

#[cfg(test)]
mod tests;
