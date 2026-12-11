// SPDX-License-Identifier: Apache-2.0
//! What a start asks of the file system where it keeps its token: each step
//! of keeping it, and who owns what it read. A start takes them as one value,
//! so that a test answers one otherwise, as another user's directory or a
//! volume that fails a step would, and leaves the rest to the system.
//!
//! What a test holds through it is what a start asks, in which order, and
//! what it makes of the answer. That the two flushes here are asked of the
//! system, and that they reach the drive, no test of the crate can tell.

use std::fs::{self, DirBuilder, File, Metadata, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;

/// The mode of the token's file, and of the draft it is linked from: its owner reads and writes it, and no one else.
#[cfg(unix)]
const OWNER_ONLY: u32 = 0o600;

/// The mode of a data directory that a start makes: its owner alone enters it.
#[cfg(unix)]
const OWNER_ONLY_DIRECTORY: u32 = 0o700;

/// What a start asks of the file system; each call is the system's own unless a test answers it.
///
/// # Examples
///
/// ```
/// use std::{io, path::Path};
///
/// use munus_cli::serve::{Files, Token};
/// use munus_cli::{Error, Unkept};
///
/// /// A full volume, where no directory can be made.
/// struct Full;
///
/// impl Files for Full {
///     fn make_directory(&self, _: &Path) -> io::Result<()> {
///         Err(io::ErrorKind::StorageFull.into())
///     }
/// }
///
/// let missing = Path::new("/dev/null/data");
/// assert_eq!(Token::kept_through(&Full, missing), Err(Error::Kept(Unkept::Full)));
/// ```
pub trait Files {
    /// Makes `directory`, and each one above it that is missing, with the mode `0700`; one that
    /// is there stays as it is.
    ///
    /// # Errors
    ///
    /// The system's, when it makes none.
    fn make_directory(&self, directory: &Path) -> io::Result<()> {
        let mut builder = DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, OWNER_ONLY_DIRECTORY);
        builder.create(directory)
    }

    /// Makes the file `draft` with the mode `0600`, where nothing is, and returns it to be written.
    ///
    /// # Errors
    ///
    /// The system's, when it makes none.
    fn make_draft(&self, draft: &Path) -> io::Result<File> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, OWNER_ONLY);
        options.open(draft)
    }

    /// Writes `line` to `draft`, and asks the system to flush it to the drive.
    ///
    /// # Errors
    ///
    /// The system's, when the line is not written whole, or the system says it is not flushed.
    fn write(&self, draft: &mut File, line: &str) -> io::Result<()> {
        draft.write_all(line.as_bytes())?;
        draft.sync_all()
    }

    /// Links `draft` at `token`, which fails where anything is.
    ///
    /// # Errors
    ///
    /// The system's: `AlreadyExists` where anything is at `token`, and otherwise whatever it says
    /// of a link it does not make.
    fn link(&self, draft: &Path, token: &Path) -> io::Result<()> {
        fs::hard_link(draft, token)
    }

    /// Opens `directory`, to flush it once the token is linked there.
    ///
    /// # Errors
    ///
    /// The system's, when it is not opened, as where this user may write it and not read it.
    fn open_directory(&self, directory: &Path) -> io::Result<File> {
        File::open(directory)
    }

    /// Asks the system to flush `directory` to the drive: the names in it, which flushing a file
    /// does not.
    ///
    /// # Errors
    ///
    /// The system's, when it says the directory is not flushed.
    fn flush(&self, directory: &File) -> io::Result<()> {
        directory.sync_all()
    }

    /// Returns the user who owns what is at the path, of which `found` was read.
    #[cfg(unix)]
    fn owner(&self, _: &Path, found: &Metadata) -> u32 {
        std::os::unix::fs::MetadataExt::uid(found)
    }

    /// Returns `0`, the one user there is off Unix, whoever owns what is at the path.
    #[cfg(not(unix))]
    fn owner(&self, _: &Path, _: &Metadata) -> u32 {
        0
    }
}

/// The file system of the machine the program runs on.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{SystemFiles, Token};
/// use munus_cli::{Error, Unkept};
///
/// let file = std::path::Path::new("/dev/null");
/// assert_eq!(Token::kept_through(&SystemFiles, file), Err(Error::Kept(Unkept::NotADirectory)));
/// ```
#[derive(Clone, Copy, Debug)]
pub struct SystemFiles;

impl Files for SystemFiles {}
