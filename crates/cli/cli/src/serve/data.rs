// SPDX-License-Identifier: Apache-2.0
//! The data directory: where a start that keeps what it serves keeps its
//! development token, in the file [`FILE`], so that a restart on the same
//! directory gives the same token.
//!
//! A directory the start makes is made with the mode `0700`. A token is
//! written to a draft, a file of the start's own beside `token` with the mode
//! `0600`, flushed to the drive, and only then linked at `token`, which fails
//! where anything is; the directory is then flushed, so that a crash does not
//! lose the token's name, and the draft's name is removed. So `token` is
//! either missing or whole: two starts that race on one directory keep one
//! token, the one linked first, which the other reads, and a start killed at
//! any step leaves at most a draft, which no start reads. A volume that has
//! no hard links, as FAT and exFAT have none, keeps no token: it keeps no
//! modes either, so the token could not be kept from other users there.
//!
//! On Unix, as a database refuses a data directory it does not own or that
//! others may enter, and a shell's keys refuse a file others could replace, a
//! start refuses a directory that group or others may write, or that another
//! user owns, since either can put a token there; and it reuses a kept token
//! only from a regular file of its own user that is no link and grants
//! nothing to group or others. Its user is the owner of its draft, the user
//! the system gives the files it makes, read so because `std` gives no
//! process's user id.
//!
//! In development the token guards against other local users who are not
//! root, and three things are not read: access control lists; the directories
//! above the data directory; and whether the volume is mounted with its
//! ownership ignored, as macOS mounts removable ones, where every file is
//! given as the reader's own.
//!
//! A refusal leaves what the directory held as it was, its draft removed, and
//! says what to change. Where the flush of the directory is what failed, the
//! token stays too, whole, since another start may have read it.

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use super::look::{self, Look};
use super::token::{digits, drawn};
use super::{Files, SystemFiles, Token};
use crate::{Error, Unkept};

/// The file of the data directory that keeps the token.
pub const FILE: &str = "token";

impl Token {
    /// Returns the token kept in `directory`: the one its file [`FILE`] holds, or one made
    /// and kept there with the mode `0600` where nothing is at that path, the directory made
    /// with the mode `0700` where it is missing.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] with why: the directory is none, cannot be reached, lets group or
    /// others write to it, or is another user's; its volume is full, or does not link or flush
    /// the token; or the token's path holds a link, no regular file, another user's file, a
    /// file that grants group or others access, or no token. [`Error::Random`] when a token or
    /// its draft's name cannot be drawn.
    pub fn kept(directory: &Path) -> Result<Self, Error> {
        Self::kept_through(&SystemFiles, directory)
    }

    /// Returns the token kept in `directory`, as [`Token::kept`] does, through `files`.
    ///
    /// # Errors
    ///
    /// As [`Token::kept`] fails.
    pub fn kept_through(files: &dyn Files, directory: &Path) -> Result<Self, Error> {
        let found = prepared(files, directory)?;
        look::closed(&found).map_err(Error::Kept)?;
        let mut draft = Draft::made(files, directory)?;
        let user = draft.owner()?;
        look::owned(&found, user).map_err(Error::Kept)?;
        let file = directory.join(FILE);
        if let Some(kept) = reused(files, &file, user)? {
            return Ok(kept);
        }
        let token = Self::made()?;
        match draft.keep(&token, directory, &file) {
            Ok(()) => Ok(token),
            // Another start on the same directory kept its token first, whole: it is the one,
            // if it holds as a kept token must.
            Err(Error::Kept(Unkept::Taken)) => {
                reused(files, &file, user)?.ok_or(Error::Kept(Unkept::Taken))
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
    /// already at `file`, which is left as it is; and as [`Token::kept`] fails where its
    /// directory keeps none.
    pub fn keep(&self, file: &Path) -> Result<(), Error> {
        let directory = match file.parent() {
            Some(above) if above.as_os_str().is_empty() => Path::new("."),
            Some(above) => above,
            None => return Err(Error::Kept(Unkept::Unreachable)),
        };
        Draft::made(&SystemFiles, directory)?.keep(self, directory, file)
    }
}

/// Makes `directory` where it is missing, and returns what is there once its links are followed.
fn prepared(files: &dyn Files, directory: &Path) -> Result<Look, Error> {
    let made = files.make_directory(directory);
    match fs::metadata(directory) {
        // What the directory is, its checks read: a path that holds a file could not be made a
        // directory, and is said there.
        Ok(found) => Ok(Look::of(&found, files.owner(directory, &found))),
        Err(lost) => Err(refused(&made.err().unwrap_or(lost), Unkept::Unreachable)),
    }
}

/// Returns the fault of a step that the file system refused with `failed`: that its volume is
/// full, at whatever step, or `otherwise`.
fn refused(failed: &io::Error, otherwise: Unkept) -> Error {
    let full = matches!(
        failed.kind(),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
    );
    Error::Kept(if full { Unkept::Full } else { otherwise })
}

/// Returns the token kept in `file`, none when nothing is at its path; or why it is not
/// reused: a link, dangling or not, no regular file, another user's file, a file that grants
/// group or others access, a file replaced between the look and the read, or one that holds no
/// token.
fn reused(files: &dyn Files, file: &Path, user: u32) -> Result<Option<Token>, Error> {
    let seen = match fs::symlink_metadata(file) {
        Ok(seen) => Look::of(&seen, files.owner(file, &seen)),
        Err(failed) if failed.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Error::Kept(Unkept::Unreachable)),
    };
    let mut opened = look::opened(&seen, user, || {
        let opened = File::open(file).map_err(|_| Error::Kept(Unkept::Unreachable))?;
        let held = opened
            .metadata()
            .map_err(|_| Error::Kept(Unkept::Unreachable))?;
        let look = Look::of(&held, files.owner(file, &held));
        Ok((opened, look))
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
struct Draft<'f> {
    files: &'f dyn Files,
    path: PathBuf,
    file: File,
}

impl<'f> Draft<'f> {
    /// Returns a draft made in `directory` with the mode `0600`.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] with [`Unkept::Full`] when the volume is, or with
    /// [`Unkept::Unreachable`] when the file cannot be made otherwise; and [`Error::Random`]
    /// when its name cannot be drawn.
    fn made(files: &'f dyn Files, directory: &Path) -> Result<Self, Error> {
        let path = directory.join(format!("{FILE}.draft.{}", digits(&drawn::<8>()?)));
        let file = files
            .make_draft(&path)
            .map_err(|failed| refused(&failed, Unkept::Unreachable))?;
        Ok(Self { files, path, file })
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
            .map(|made| self.files.owner(&self.path, &made))
            .map_err(|_| Error::Kept(Unkept::Unreachable))
    }

    /// Keeps `token` at `file`, in `directory`: writes it to the draft, flushed, links it at
    /// `file`, which then holds it whole, and flushes the directory.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] with [`Unkept::Full`] when the volume is, at whatever step; with
    /// [`Unkept::Taken`] when a file or a link, dangling or not, is already at `file`, which is
    /// left as it is; with [`Unkept::Unlinked`] when the link fails otherwise, whatever the
    /// system gives for it; with [`Unkept::Unflushed`] when the directory is not flushed; and
    /// with [`Unkept::Unreachable`] when the directory cannot be read or the draft written.
    fn keep(&mut self, token: &Token, directory: &Path, file: &Path) -> Result<(), Error> {
        // Opened before the link, so that a directory this user cannot read is refused with no
        // token in it.
        let opened =
            File::open(directory).map_err(|failed| refused(&failed, Unkept::Unreachable))?;
        self.files
            .write(&mut self.file, &format!("{}\n", token.as_str()))
            .map_err(|failed| refused(&failed, Unkept::Unreachable))?;
        self.files.link(&self.path, file).map_err(|failed| {
            if failed.kind() == io::ErrorKind::AlreadyExists {
                Error::Kept(Unkept::Taken)
            } else {
                refused(&failed, Unkept::Unlinked)
            }
        })?;
        self.files
            .flush(&opened)
            .map_err(|failed| refused(&failed, Unkept::Unflushed))
    }
}

impl Drop for Draft<'_> {
    /// Removes the draft's name; a token linked from it keeps its own.
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
