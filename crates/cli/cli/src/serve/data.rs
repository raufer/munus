// SPDX-License-Identifier: Apache-2.0
//! The data directory: where a start that keeps what it serves keeps its
//! development token, in the file [`FILE`], so that a restart on the same
//! directory gives the same token.
//!
//! A directory the start makes is made with the mode `0700`. A token is
//! written to a draft, a file of the start's own beside `token` with the mode
//! `0600`, flushed to the drive, and only then linked at `token`, which fails
//! where anything is; the draft's name is then removed. So `token` is either
//! missing or whole: two starts that race on one directory keep one token,
//! the one linked first, which the other reads, and a start killed at any
//! step leaves at most a draft, which no start reads.
//!
//! On Unix, as a database refuses a data directory it does not own or that
//! others may enter, and a shell's keys refuse a file others could replace, a
//! start refuses a directory that group or others may write, or that another
//! user owns, since either can put a token there; and it reuses a kept token
//! only from a regular file of its own user that is no link and grants
//! nothing to group or others. Its user is the owner of its draft, the user
//! the system gives the files it makes, read so because `std` gives no
//! process's user id. Access control lists, and the directories above the
//! data directory, are not read: in development the token guards against
//! other local users who are not root. A refusal leaves the directory as it
//! was, its draft removed, and says what to change.

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};

use super::Token;
use super::look::{self, Look};
use super::token::{digits, drawn};
use crate::{Error, Unkept};

/// The file of the data directory that keeps the token.
pub const FILE: &str = "token";

/// The mode of the token's file, and of the draft it is linked from: its owner reads and writes it, and no one else.
#[cfg(unix)]
const OWNER_ONLY: u32 = 0o600;

/// The mode of a data directory that a start makes: its owner alone enters it.
#[cfg(unix)]
const OWNER_ONLY_DIRECTORY: u32 = 0o700;

impl Token {
    /// Returns the token kept in `directory`: the one its file [`FILE`] holds, or one made
    /// and kept there with the mode `0600` where nothing is at that path, the directory made
    /// with the mode `0700` where it is missing.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] with why, which leaves the directory as it was: the directory is
    /// none, cannot be reached, lets group or others write to it, or is another user's; or
    /// the token's path holds a link, no regular file, another user's file, a file that
    /// grants group or others access, or no token. [`Error::Random`] when a token or its
    /// draft's name cannot be drawn.
    pub fn kept(directory: &Path) -> Result<Self, Error> {
        let found = prepared(directory)?;
        look::closed(&found).map_err(Error::Kept)?;
        let mut draft = Draft::made(directory)?;
        let user = draft.owner()?;
        look::owned(&found, user).map_err(Error::Kept)?;
        let file = directory.join(FILE);
        if let Some(kept) = reused(&file, user)? {
            return Ok(kept);
        }
        let token = Self::made()?;
        match draft.keep(&token, &file) {
            Ok(()) => Ok(token),
            // Another start on the same directory kept its token first, whole: it is the one,
            // if it holds as a kept token must.
            Err(Error::Kept(Unkept::Taken)) => {
                reused(&file, user)?.ok_or(Error::Kept(Unkept::Taken))
            }
            Err(failed) => Err(failed),
        }
    }

    /// Keeps the token at `file` with the mode `0600`, whole from the moment it is there:
    /// written to a draft beside `file`, flushed to the drive, and linked at `file`, the one
    /// way a token is kept, which never writes through what is at `file`.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] with [`Unkept::Taken`] when a file or a link, dangling or not, is
    /// already at `file`, which is left as it is; with [`Unkept::Unreachable`] when the draft
    /// cannot be made, written or linked. [`Error::Random`] when the draft's name cannot be
    /// drawn.
    pub fn keep(&self, file: &Path) -> Result<(), Error> {
        let directory = file.parent().ok_or(Error::Kept(Unkept::Unreachable))?;
        Draft::made(directory)?.keep(self, file)
    }
}

/// Makes `directory` where it is missing, with the mode `0700`, and returns what is there once
/// its links are followed.
fn prepared(directory: &Path) -> Result<Look, Error> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, OWNER_ONLY_DIRECTORY);
    // What the directory is, the look below reads: a path that holds a file fails here and
    // is said there.
    let _ = builder.create(directory);
    fs::metadata(directory)
        .map(|found| Look::of(&found))
        .map_err(|_| Error::Kept(Unkept::Unreachable))
}

/// Returns the token kept in `file`, none when nothing is at its path; or why it is not
/// reused: a link, dangling or not, no regular file, another user's file, a file that grants
/// group or others access, a file replaced between the look and the read, or one that holds no
/// token.
fn reused(file: &Path, user: u32) -> Result<Option<Token>, Error> {
    let seen = match fs::symlink_metadata(file) {
        Ok(seen) => Look::of(&seen),
        Err(failed) if failed.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Error::Kept(Unkept::Unreachable)),
    };
    let mut opened = look::opened(&seen, user, || {
        let opened = File::open(file).map_err(|_| Error::Kept(Unkept::Unreachable))?;
        let held = opened
            .metadata()
            .map_err(|_| Error::Kept(Unkept::Unreachable))?;
        Ok((opened, Look::of(&held)))
    })?;
    let mut text = String::new();
    opened
        .read_to_string(&mut text)
        .map_err(|_| Error::Kept(Unkept::Spoilt))?;
    Token::read(text.trim_end_matches('\n'))
        .map(Some)
        .ok_or(Error::Kept(Unkept::Spoilt))
}

/// A file of the start's own in a directory, that a token is written to before it is linked at
/// its path: under a name that the start draws at random, so that no two starts share one. Its
/// name is removed when it is dropped, whatever came of it.
struct Draft {
    path: PathBuf,
    file: File,
}

impl Draft {
    /// Returns a draft made in `directory` with the mode `0600`.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] with [`Unkept::Unreachable`] when the file cannot be made, and
    /// [`Error::Random`] when its name cannot be drawn.
    fn made(directory: &Path) -> Result<Self, Error> {
        let path = directory.join(format!("{FILE}.draft.{}", digits(&drawn::<8>()?)));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, OWNER_ONLY);
        let file = options
            .open(&path)
            .map_err(|_| Error::Kept(Unkept::Unreachable))?;
        Ok(Self { path, file })
    }

    /// Returns the user who owns the draft: the one the system gives the files that this
    /// process makes, which is its effective user.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] with [`Unkept::Unreachable`] when the draft cannot be read.
    fn owner(&self) -> Result<u32, Error> {
        self.file
            .metadata()
            .map(|made| Look::of(&made).owner())
            .map_err(|_| Error::Kept(Unkept::Unreachable))
    }

    /// Writes `token` to the draft, flushes it to the drive, and links it at `file`, which
    /// holds the token whole or not at all.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] with [`Unkept::Taken`] when a file or a link, dangling or not, is
    /// already at `file`, and with [`Unkept::Unreachable`] when the draft cannot be written or
    /// linked.
    fn keep(&mut self, token: &Token, file: &Path) -> Result<(), Error> {
        writeln!(self.file, "{}", token.as_str())
            .and_then(|()| self.file.sync_all())
            .map_err(|_| Error::Kept(Unkept::Unreachable))?;
        fs::hard_link(&self.path, file).map_err(|failed| {
            if failed.kind() == io::ErrorKind::AlreadyExists {
                Error::Kept(Unkept::Taken)
            } else {
                Error::Kept(Unkept::Unreachable)
            }
        })
    }
}

impl Drop for Draft {
    /// Removes the draft's name; a token linked from it keeps its own.
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
