// SPDX-License-Identifier: Apache-2.0
//! What a start asks of the file system where it keeps its token: each change
//! it makes there, and who owns what it read. A start takes them as one
//! value, so that a test answers one otherwise, as another user's directory,
//! a full volume or one with no hard links would, and leaves the rest to the
//! system.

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

    /// Writes `line` to `draft` and flushes it to the drive.
    ///
    /// # Errors
    ///
    /// The system's, when the line is not written whole or not flushed.
    fn write(&self, draft: &mut File, line: &str) -> io::Result<()> {
        draft.write_all(line.as_bytes())?;
        draft.sync_all()
    }

    /// Links `draft` at `token`, which fails where anything is.
    ///
    /// # Errors
    ///
    /// The system's: `AlreadyExists` where anything is at `token`, and what it gives on a volume
    /// that has no hard links, which differs from one system to another.
    fn link(&self, draft: &Path, token: &Path) -> io::Result<()> {
        fs::hard_link(draft, token)
    }

    /// Flushes `directory` to the drive: the names in it, which flushing a file does not.
    ///
    /// # Errors
    ///
    /// The system's, when it is not flushed.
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
