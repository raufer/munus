// SPDX-License-Identifier: Apache-2.0
//! What a start asks of the system in its data directory, as one value, [`Disk`]: each call that
//! keeps or opens the store and the anchor there, so that a test answers any one as a full volume
//! would; and whether the volume has room for what a start keeps there, which the start asks
//! where a step that writes failed and said no cause it can read.
//!
//! The store's and the anchor's crates keep the words of a failure to themselves, so a full
//! volume there is known only by asking the volume: [`SystemDisk`] writes as much as a start keeps
//! beside its token, [`ROOM`], flushes it and removes it.

use std::fs::{File as Opened, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;

use anchor_file::FileAnchor;
use store::Anchor;
use store_embedded::File;

use super::super::clock::Hands;
use super::{Locked, Place};

/// What a start keeps in its data directory beside its token, with room to spare: a new ledger
/// with its log, about half a mebibyte at its making, and its anchor, a few hundred bytes.
pub const ROOM: usize = 1 << 20;

/// The file that a start writes [`ROOM`] to, to ask its volume, and then removes.
pub const PROBE: &str = "room.probe";

/// A step that failed and said no cause that the start can read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsaid;

/// What a start asks of the system in its data directory: one call for each step of keeping or
/// opening its store and its anchor there, and whether the volume has room for them.
pub trait Disk {
    /// The anchor that it makes and opens.
    type Anchor: Anchor + Send + Sync + 'static;

    /// Opens and locks the token's file at `token`, whose lock lasts while the value stands.
    ///
    /// # Errors
    ///
    /// What the system said where the file could not be opened or locked.
    fn lock(&self, token: &Path) -> io::Result<Locked>;

    /// Returns whether anything is at `path`.
    ///
    /// # Errors
    ///
    /// What the system said where it could not tell.
    fn holds(&self, path: &Path) -> io::Result<bool>;

    /// Opens the anchor made before at `path`.
    ///
    /// # Errors
    ///
    /// [`Unsaid`] where it could not be opened.
    fn anchor_at(&self, path: &Path) -> Result<Self::Anchor, Unsaid>;

    /// Makes the anchor at `path`, a write.
    ///
    /// # Errors
    ///
    /// [`Unsaid`] where it could not be made.
    fn anchor_made(&self, path: &Path) -> Result<Self::Anchor, Unsaid>;

    /// Removes the file at `path`, what a draft cut short left.
    ///
    /// # Errors
    ///
    /// What the system said where it could not be removed.
    fn remove(&self, path: &Path) -> io::Result<()>;

    /// Makes a new ledger at `path`, on `hands`, a write.
    ///
    /// # Errors
    ///
    /// [`Unsaid`] where it could not be made.
    fn ledger_made(&self, path: &Path, hands: &Hands) -> Result<(), Unsaid>;

    /// Moves the file at `from` to `to`, a write of the directory.
    ///
    /// # Errors
    ///
    /// What the system said where it could not be moved.
    fn moved(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Has the directory at `directory` flushed, a write.
    ///
    /// # Errors
    ///
    /// What the system said where it could not be flushed.
    fn flushed(&self, directory: &Path) -> io::Result<()>;

    /// Opens the ledger at `path`, on `hands`, which writes its log beside it.
    ///
    /// # Errors
    ///
    /// [`Unsaid`] where it could not be opened.
    fn ledger_at(&self, path: &Path, hands: Hands) -> Result<Place, Unsaid>;

    /// Says whether the volume of `directory` has room for what a start keeps there.
    ///
    /// # Errors
    ///
    /// What the system said where it did not.
    fn room(&self, directory: &Path) -> io::Result<()>;
}

/// The system's own file system.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemDisk;

impl Disk for SystemDisk {
    type Anchor = FileAnchor;

    fn lock(&self, token: &Path) -> io::Result<Locked> {
        let file = Opened::open(token)?;
        file.lock()?;
        Ok(Locked(Some(file)))
    }

    fn holds(&self, path: &Path) -> io::Result<bool> {
        path.try_exists()
    }

    fn anchor_at(&self, path: &Path) -> Result<FileAnchor, Unsaid> {
        FileAnchor::at(path).map_err(|_| Unsaid)
    }

    fn anchor_made(&self, path: &Path) -> Result<FileAnchor, Unsaid> {
        FileAnchor::new(path).map_err(|_| Unsaid)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    fn ledger_made(&self, path: &Path, hands: &Hands) -> Result<(), Unsaid> {
        File::new(path, hands.clone()).map(drop).map_err(|_| Unsaid)
    }

    fn moved(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    fn flushed(&self, directory: &Path) -> io::Result<()> {
        Opened::open(directory)?.sync_all()
    }

    fn ledger_at(&self, path: &Path, hands: Hands) -> Result<Place, Unsaid> {
        File::at(path, hands).map(Place::File).map_err(|_| Unsaid)
    }

    fn room(&self, directory: &Path) -> io::Result<()> {
        let probe = directory.join(PROBE);
        let written = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&probe)
            .and_then(|mut file| {
                file.write_all(&vec![0; ROOM])?;
                file.sync_all()
            });
        // The probe is the start's own, and is gone whatever the write came to.
        let _removed = std::fs::remove_file(&probe);
        written
    }
}
