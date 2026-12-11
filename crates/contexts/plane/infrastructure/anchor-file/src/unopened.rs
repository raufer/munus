// SPDX-License-Identifier: Apache-2.0
//! Why an anchor's file was not made or opened, in the port's words where the port has them and in
//! words of its own for a file at another format.

use std::fmt;
use std::io::ErrorKind;

use store::{Cause, Code, Error};

/// Names why an anchor's file was not made or opened.
///
/// # Examples
///
/// ```
/// use munus_anchor_file::Unopened;
///
/// let later = Unopened::Version { holds: 2, reads: 1 };
/// assert_eq!(
///     later.to_string(),
///     "the file holds an anchor at format 2, and the anchor reads format 1"
/// );
/// assert_eq!(store::Error::from(later), store::Error::Unreadable);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unopened {
    /// What the anchor answers in place of the file: unavailable where the file or its folder is
    /// missing, where it cannot be written beside, or where a file is already there to make one
    /// at; unreadable where the file holds no anchor.
    Anchor(Error),
    /// The file holds an anchor at another format than the one this crate reads.
    Version {
        /// The format the file holds.
        holds: u64,
        /// The format this crate reads and writes.
        reads: u64,
    },
    /// The volume that holds the file, or this user's quota on it, has no room to make it or its
    /// lock, as the file system said.
    Full,
}

impl fmt::Display for Unopened {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Anchor(error) => write!(formatter, "{error}"),
            Self::Version { holds, reads } => write!(
                formatter,
                "the file holds an anchor at format {holds}, and the anchor reads format {reads}"
            ),
            Self::Full => formatter.write_str(
                "the volume that holds the file, or this user's quota on it, has no room for it",
            ),
        }
    }
}

impl std::error::Error for Unopened {}

impl From<Error> for Unopened {
    fn from(error: Error) -> Self {
        Self::Anchor(error)
    }
}

impl From<Unopened> for Error {
    /// Returns what the port answers for an anchor not opened: what the anchor answered, a file
    /// at another format as unreadable, and a full volume as unusable, named by the system's
    /// `StorageFull`, the kind of a volume with no room.
    fn from(unopened: Unopened) -> Self {
        match unopened {
            Unopened::Anchor(error) => error,
            Unopened::Version { .. } => Self::Unreadable,
            Unopened::Full => Self::Unusable(Cause::Full(Code::System(ErrorKind::StorageFull))),
        }
    }
}
