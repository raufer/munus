// SPDX-License-Identifier: Apache-2.0
//! The calls of the file system that the anchor makes, one trait, so that the one write states
//! them in their order and a test holds that order, and the real calls, each one call of `std`.
//!
//! No kill of a process can see a flush left out: what a process wrote is with the system when it
//! is ended. A power cut sees it, and no test makes one; so the calls are what is held, as the
//! embedded store holds its settings by reading them back.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Names the calls of the file system the anchor makes, each of one kind.
pub(crate) trait Disk {
    /// The lock on the anchor's lock file, held until it is dropped.
    type Lock;
    /// A file being written.
    type Writing;

    /// Returns the path a path names once its links are followed: the real file.
    fn resolve(&self, path: &Path) -> io::Result<PathBuf>;

    /// Returns whether anything is at a path, a link included.
    fn exists(&self, path: &Path) -> io::Result<bool>;

    /// Opens the lock file at a path, making it where it is missing and never truncating it, and
    /// takes its exclusive lock, waiting while another holds it.
    fn lock(&self, path: &Path) -> io::Result<Self::Lock>;

    /// Returns every byte of a file.
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;

    /// Makes a file at a path to write, emptying one that is there.
    fn create(&self, path: &Path) -> io::Result<Self::Writing>;

    /// Writes every byte given to a file being written.
    fn write(&self, file: &mut Self::Writing, bytes: &[u8]) -> io::Result<()>;

    /// Flushes a file being written, its bytes and what the system keeps of it, to the drive.
    fn sync(&self, file: &Self::Writing) -> io::Result<()>;

    /// Moves a file to a path in its folder, in place of what is there, in one step.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Flushes a folder's entries to the drive, so that a rename in it outlives a power cut.
    fn sync_folder(&self, folder: &Path) -> io::Result<()>;
}

/// The file system itself, through `std`.
///
/// A flush is `sync_all`: `fsync` on Linux, which writes through the drive's cache, and
/// `F_FULLFSYNC` on macOS, which asks the drive to empty its cache, as `std` makes it there. A
/// lock is `File::lock`, `flock` with `LOCK_EX`, which the system ends when the last descriptor of
/// its file closes, on whatever end of its process.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Os;

impl Disk for Os {
    type Lock = File;
    type Writing = File;

    fn resolve(&self, path: &Path) -> io::Result<PathBuf> {
        fs::canonicalize(path)
    }

    fn exists(&self, path: &Path) -> io::Result<bool> {
        match fs::symlink_metadata(path) {
            Ok(_) => Ok(true),
            Err(failure) if failure.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(failure) => Err(failure),
        }
    }

    fn lock(&self, path: &Path) -> io::Result<File> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        file.lock()?;
        Ok(file)
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        fs::read(path)
    }

    fn create(&self, path: &Path) -> io::Result<File> {
        File::create(path)
    }

    fn write(&self, file: &mut File, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)
    }

    fn sync(&self, file: &File) -> io::Result<()> {
        file.sync_all()
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    fn sync_folder(&self, folder: &Path) -> io::Result<()> {
        File::open(folder)?.sync_all()
    }
}
