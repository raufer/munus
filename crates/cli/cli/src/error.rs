// SPDX-License-Identifier: Apache-2.0
//! The crate's one error: a fault of the program itself, never a refusal.
//!
//! A refusal is data: an [`Output`](wire::Output) that carries it is printed
//! like any other. A fault means the program could not make an output at all,
//! and no reason of the registry names that, so it is noted on standard error
//! and the program exits with the class `1`.

use std::fmt;

/// What stopped the program before it had an output to print.
///
/// Each member is a condition, and its message names no value.
///
/// # Examples
///
/// ```
/// assert_eq!(
///     munus_cli::Error::Ended.to_string(),
///     "a leaf's thread ended without giving what it ran to",
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// A text or a line that the program made is one that the wire refuses.
    Wire(wire::Error),
    /// A value did not become JSON, or the JSON did not become a value.
    Json,
    /// No thread could be started to run a leaf.
    Thread,
    /// A leaf's thread ended without giving what it ran to.
    Ended,
    /// A stream could not be written.
    Write,
    /// The system gave no random bytes for a development token.
    Random,
    /// A development token could not be kept in its data directory, or reused from it, for
    /// what the directory holds: a state that stays until it is changed, so the message says
    /// the change.
    Kept(Unkept),
}

/// Why a data directory keeps no development token, each with the change that clears it.
///
/// The registry has no reason for these, so each is a fault of the start, and
/// its note says what to change: running the start again changes nothing.
///
/// # Examples
///
/// ```
/// let kept = munus_cli::Error::Kept(munus_cli::Unkept::Exposed);
/// assert!(kept.to_string().ends_with("make it 0600, or remove it"));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unkept {
    /// `--data` names something that is not a directory.
    NotADirectory,
    /// The directory cannot be made, read or written by this user.
    Unreachable,
    /// The directory's volume has no room left, or this user's quota on it has none.
    Full,
    /// The token was written, and could not be linked into place, as on a volume with no hard links.
    Unlinked,
    /// The token is in place, and the directory could not be flushed, so a crash could lose it.
    Unflushed,
    /// Group or others may write to the directory, so another user could put a token there.
    Shared,
    /// Another user owns the directory, and may write it whatever its mode.
    Foreign,
    /// The token's file is a link, which would read a token from elsewhere.
    Link,
    /// The token's name holds no regular file: a directory, a pipe or a device.
    Unusual,
    /// Another user owns the token's file, and may have written it.
    Planted,
    /// The token's file grants group or others access.
    Exposed,
    /// The token's file holds no development token.
    Spoilt,
    /// A file or a link is already at the path a token was to be written to.
    Taken,
}

impl fmt::Display for Unkept {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotADirectory => {
                "`--data` names a path that is not a directory: name a directory, or a path where nothing is, which the start makes"
            }
            Self::Unreachable => {
                "the data directory cannot be made, read or written by this user: name with `--data` a directory this user can write"
            }
            Self::Full => {
                "the data directory's volume is full, or this user's quota on it is: free space there, or name with `--data` a directory on another volume"
            }
            Self::Unlinked => {
                "the data directory's volume did not link the token into place, as one with no hard links, such as FAT or exFAT, does not: name with `--data` a directory on another volume"
            }
            Self::Unflushed => {
                "the data directory's volume did not flush the directory once the token was in it, so a crash could lose the token: name with `--data` a directory on another volume"
            }
            Self::Shared => {
                "the data directory lets group or others write to it, so another user could put a token there: make it 0700, or name another with `--data`"
            }
            Self::Foreign => {
                "another user owns the data directory, and could put a token there: name with `--data` a directory this user owns"
            }
            Self::Link => {
                "the data directory's `token` is a link, or was replaced as it was read: remove it, so that the start makes the token there"
            }
            Self::Unusual => {
                "the data directory's `token` is not a regular file: remove it, so that the start makes the token there"
            }
            Self::Planted => {
                "another user owns the data directory's file `token`, and may have written it: remove it, so that the start makes the token there"
            }
            Self::Exposed => {
                "the data directory's file `token` grants group or others access: make it 0600, or remove it"
            }
            Self::Spoilt => {
                "the data directory's file `token` holds no development token: remove it, so that the start makes one"
            }
            Self::Taken => {
                "a file or a link is already where the token was to be written: remove it, so that the start makes the token there"
            }
        })
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wire(error) => write!(
                formatter,
                "a text or a line that the program made is one that the wire refuses: {error}"
            ),
            Self::Json => formatter
                .write_str("a value did not become JSON, or the JSON did not become a value"),
            Self::Thread => formatter.write_str("no thread could be started to run a leaf"),
            Self::Ended => {
                formatter.write_str("a leaf's thread ended without giving what it ran to")
            }
            Self::Write => formatter.write_str("a stream could not be written"),
            Self::Random => {
                formatter.write_str("the system gave no random bytes for a development token")
            }
            Self::Kept(why) => write!(formatter, "{why}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<wire::Error> for Error {
    fn from(error: wire::Error) -> Self {
        Self::Wire(error)
    }
}

impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        Self::Json
    }
}

impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        Self::Write
    }
}
