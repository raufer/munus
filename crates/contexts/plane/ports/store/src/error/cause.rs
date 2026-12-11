// SPDX-License-Identifier: Apache-2.0
//! Why a store cannot be used as it stands: a failure that no call made again clears until
//! someone changes the store's place, its volume, its files or its server. Each adapter sorts its
//! database's own codes into these causes, and each cause keeps the code it was sorted from, which
//! a log names and no answer carries.

use std::fmt;
use std::io::ErrorKind;

/// The database's own code for a failure, as its documentation names it.
///
/// # Examples
///
/// ```
/// use munus_store::Code;
///
/// assert_eq!(Code::Sqlite("SQLITE_FULL").to_string(), "SQLITE_FULL");
/// assert_eq!(Code::Sqlstate(*b"42501").to_string(), "SQLSTATE 42501");
/// assert_eq!(Code::System(std::io::ErrorKind::StorageFull).to_string(), "the system's `StorageFull`");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Code {
    /// A result code of SQLite, by its name: the extended code's where it decides the cause, as
    /// `SQLITE_IOERR_SHMSIZE`, the primary code's otherwise, as `SQLITE_FULL`.
    Sqlite(&'static str),
    /// A SQLSTATE of Postgres: its five characters.
    Sqlstate([u8; 5]),
    /// The kind of an error the operating system answered, as Rust names it.
    System(ErrorKind),
    /// A failure the database's driver found itself, which carries no code of the database, by
    /// the driver's name for it.
    Driver(&'static str),
}

impl fmt::Display for Code {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sqlite(name) => formatter.write_str(name),
            Self::Sqlstate(code) => {
                write!(formatter, "SQLSTATE {}", String::from_utf8_lossy(code))
            }
            Self::System(kind) => write!(formatter, "the system's `{kind:?}`"),
            Self::Driver(name) => write!(formatter, "the driver's `{name}`"),
        }
    }
}

/// Why a store cannot be used as it stands, with the database's own code it was sorted from.
///
/// # Examples
///
/// ```
/// use munus_store::{Cause, Code, Error};
///
/// let full = Cause::Full(Code::Sqlite("SQLITE_FULL"));
/// assert_eq!(full.word(), "full");
/// assert_eq!(Error::Unusable(full).code(), "unusable");
/// assert_eq!(
///     Error::Unusable(full).to_string(),
///     "the store cannot be used as it stands: the volume that holds it, or this user's quota \
///      on it, is full (SQLITE_FULL)"
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cause {
    /// The volume that holds the store, or this user's quota on it, has no room for a write.
    Full(Code),
    /// The store's files, or its server, take no writes: a read-only file or mount, a file moved
    /// since it was opened, a server that is a standby.
    ReadOnly(Code),
    /// The store's files are corrupt, or are no store's.
    Corrupt(Code),
    /// The store's files, or its database, cannot be opened or changed as this user, or are gone.
    Unopenable(Code),
    /// The system answered an error of input or output that names no other cause.
    Io(Code),
    /// The store met what it never writes or asks for: a constraint, a statement, a schema or a
    /// call it does not expect, as a file changed by hand or a fault of the store gives.
    Unexpected(Code),
}

impl Cause {
    /// Every cause, each with a code, in the order of the sum.
    pub const ALL: &'static [Self] = &[
        Self::Full(Code::Sqlite("SQLITE_FULL")),
        Self::ReadOnly(Code::Sqlite("SQLITE_READONLY")),
        Self::Corrupt(Code::Sqlite("SQLITE_CORRUPT")),
        Self::Unopenable(Code::Sqlite("SQLITE_CANTOPEN")),
        Self::Io(Code::Sqlite("SQLITE_IOERR")),
        Self::Unexpected(Code::Sqlite("SQLITE_ERROR")),
    ];

    /// Returns the cause's word, which is stable: a log may name the cause by it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Full(_) => "full",
            Self::ReadOnly(_) => "read_only",
            Self::Corrupt(_) => "corrupt",
            Self::Unopenable(_) => "unopenable",
            Self::Io(_) => "io",
            Self::Unexpected(_) => "unexpected",
        }
    }

    /// Returns the database's own code the cause was sorted from.
    #[must_use]
    pub const fn code(self) -> Code {
        match self {
            Self::Full(code)
            | Self::ReadOnly(code)
            | Self::Corrupt(code)
            | Self::Unopenable(code)
            | Self::Io(code)
            | Self::Unexpected(code) => code,
        }
    }

    /// Returns what happened, as a clause, without the code.
    const fn message(self) -> &'static str {
        match self {
            Self::Full(_) => "the volume that holds it, or this user's quota on it, is full",
            Self::ReadOnly(_) => "its files, or its server, take no writes",
            Self::Corrupt(_) => "its files are corrupt, or are no store's",
            Self::Unopenable(_) => "it cannot be opened or changed as this user, or is gone",
            Self::Io(_) => "the system failed an input or an output",
            Self::Unexpected(_) => "it met what it never writes or asks for",
        }
    }
}

impl fmt::Display for Cause {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} ({})", self.message(), self.code())
    }
}
