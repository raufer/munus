// SPDX-License-Identifier: Apache-2.0
//! The data directory: where a start that keeps what it serves keeps its
//! development token, in the file [`FILE`], so that a restart on the same
//! directory gives the same token.
//!
//! A directory the start makes is made with the mode `0700`, and the token's
//! file with `0600`, only where nothing is at its path, never through a file
//! or a link that is there, so that two starts on one directory keep one
//! token. On Unix, as a database refuses a data directory others may enter
//! and a shell's keys refuse a file others could replace, a start refuses a
//! directory that group or others may write, since whoever writes it can
//! swap the token; and it reuses a kept token only from a regular file that
//! is no link and grants nothing to group or others. A refusal leaves the
//! directory as it is, and says what to change.

use std::fs::{self, DirBuilder, File, Metadata, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::Path;

use super::Token;
use crate::{Error, Unkept};

/// The file of the data directory that keeps the token.
pub const FILE: &str = "token";

/// The mode of the token's file: its owner reads and writes it, and no one else.
#[cfg(unix)]
const OWNER_ONLY: u32 = 0o600;

/// The mode of a data directory that a start makes: its owner alone enters it.
#[cfg(unix)]
const OWNER_ONLY_DIRECTORY: u32 = 0o700;

/// The bits of a mode that let group or others write.
#[cfg(unix)]
const OTHERS_WRITE: u32 = 0o022;

/// The bits of a mode that grant group or others anything.
#[cfg(unix)]
const OTHERS_ANY: u32 = 0o077;

impl Token {
    /// Returns the token kept in `directory`: the one its file [`FILE`] holds, or one made
    /// and kept there with the mode `0600` where nothing is at that path, the directory made
    /// with the mode `0700` where it is missing.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] with why, which leaves the directory as it is: the directory is
    /// none, cannot be reached, or lets group or others write to it; or the token's path
    /// holds a link, no regular file, a file that grants group or others access, or no
    /// token. [`Error::Random`] when a token cannot be made.
    pub fn kept(directory: &Path) -> Result<Self, Error> {
        checked(directory)?;
        let file = directory.join(FILE);
        if let Some(kept) = reused(&file)? {
            return Ok(kept);
        }
        let token = Self::made()?;
        match token.keep(&file) {
            Ok(()) => Ok(token),
            // Another start on the same directory kept its token first: it is the one, if it
            // holds as a kept token must.
            Err(Error::Kept(Unkept::Taken)) => reused(&file)?.ok_or(Error::Kept(Unkept::Spoilt)),
            Err(failed) => Err(failed),
        }
    }

    /// Writes the token to `file` with the mode `0600`, making the file, and flushes it to
    /// the drive: the one write of a token, which never writes through what is at `file`.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] with [`Unkept::Taken`] when a file or a link, dangling or not, is
    /// already at `file`, which is left as it is; with [`Unkept::Unreachable`] when the file
    /// cannot be made or written.
    pub fn keep(&self, file: &Path) -> Result<(), Error> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, OWNER_ONLY);
        let mut kept = options.open(file).map_err(|failed| {
            if failed.kind() == io::ErrorKind::AlreadyExists {
                Error::Kept(Unkept::Taken)
            } else {
                Error::Kept(Unkept::Unreachable)
            }
        })?;
        writeln!(kept, "{}", self.as_str())
            .and_then(|()| kept.sync_all())
            .map_err(|_| Error::Kept(Unkept::Unreachable))
    }
}

/// Makes `directory` where it is missing, with the mode `0700`, and holds that it is a
/// directory that neither group nor others may write.
fn checked(directory: &Path) -> Result<(), Error> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, OWNER_ONLY_DIRECTORY);
    // What the directory is, the check below reads: a path that holds a file fails here and
    // is said there.
    let _ = builder.create(directory);
    let found = fs::metadata(directory).map_err(|_| Error::Kept(Unkept::Unreachable))?;
    if !found.is_dir() {
        return Err(Error::Kept(Unkept::NotADirectory));
    }
    if grants(&found, Grant::Write) {
        return Err(Error::Kept(Unkept::Shared));
    }
    Ok(())
}

/// Returns the token kept in `file`, none when nothing is at its path; or why it is not
/// reused: a link, dangling or not, no regular file, a file that grants group or others
/// access, a file replaced between the look and the read, or one that holds no token.
fn reused(file: &Path) -> Result<Option<Token>, Error> {
    let seen = match fs::symlink_metadata(file) {
        Ok(seen) => seen,
        Err(failed) if failed.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Error::Kept(Unkept::Unreachable)),
    };
    if seen.file_type().is_symlink() {
        return Err(Error::Kept(Unkept::Link));
    }
    if !seen.is_file() {
        return Err(Error::Kept(Unkept::Unusual));
    }
    let mut opened = File::open(file).map_err(|_| Error::Kept(Unkept::Unreachable))?;
    let held = opened
        .metadata()
        .map_err(|_| Error::Kept(Unkept::Unreachable))?;
    if !same(&seen, &held) {
        return Err(Error::Kept(Unkept::Link));
    }
    if grants(&held, Grant::Any) {
        return Err(Error::Kept(Unkept::Exposed));
    }
    let mut text = String::new();
    opened
        .read_to_string(&mut text)
        .map_err(|_| Error::Kept(Unkept::Spoilt))?;
    Token::read(text.trim_end_matches('\n'))
        .map(Some)
        .ok_or(Error::Kept(Unkept::Spoilt))
}

/// What a mode is asked whether it grants group or others.
#[derive(Clone, Copy)]
enum Grant {
    /// Writing.
    Write,
    /// Anything.
    Any,
}

/// Returns whether `found` grants group or others what `grant` names; off Unix, never.
#[cfg(unix)]
fn grants(found: &Metadata, grant: Grant) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    let bits = match grant {
        Grant::Write => OTHERS_WRITE,
        Grant::Any => OTHERS_ANY,
    };
    found.permissions().mode() & bits != 0
}

/// Returns whether `found` grants group or others what `grant` names; off Unix, never.
#[cfg(not(unix))]
fn grants(_: &Metadata, _: Grant) -> bool {
    false
}

/// Returns whether `seen`, read at the path, and `held`, read from the file opened, are one
/// file, so that nothing replaced it between the two; off Unix, always.
#[cfg(unix)]
fn same(seen: &Metadata, held: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    (seen.dev(), seen.ino()) == (held.dev(), held.ino())
}

/// Returns whether `seen` and `held` are one file; off Unix, always.
#[cfg(not(unix))]
fn same(_: &Metadata, _: &Metadata) -> bool {
    true
}
