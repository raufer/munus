// SPDX-License-Identifier: Apache-2.0
//! What a failure of SQLite answers: what it holds that does not read back as what was written
//! is [`Error::Unreadable`], and every other failure, a lock waited for past the busy timeout
//! among them, is [`Error::Unavailable`]. A failure inside a commit rolls the commit back, and a
//! failure of its last statement may or may not have landed it, as the port says. Where a store
//! is made or opened, why it was not is [`Unopened`], and a full volume is named there,
//! [`Unopened::Full`], since the change that clears it is the volume's.

use std::fmt;

use rusqlite::ErrorCode;
use store::Error;

/// Names why a store on a file was not opened.
///
/// # Examples
///
/// ```
/// use munus_store_embedded::Unopened;
///
/// let older = Unopened::Version { holds: 3, reads: 4 };
/// assert_eq!(
///     older.to_string(),
///     "the file holds the store's schema at version 3, and the store reads version 4"
/// );
/// assert_eq!(store::Error::from(older), store::Error::Unreadable);
///
/// let journal = Unopened::Setting {
///     setting: "journal_mode",
///     answered: "delete".to_owned(),
///     given: "wal".to_owned(),
/// };
/// assert_eq!(store::Error::from(journal), store::Error::Unavailable);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unopened {
    /// What the store answers in place of an opening: SQLite failed, or the file is missing.
    Store(Error),
    /// The file holds the schema at another version than the one the store reads, which
    /// moving a file forward, a command of the host's, would bring it to.
    Version {
        /// The version the file holds, as `user_version` says it.
        holds: i64,
        /// The version the store reads: the number of its migrations.
        reads: i64,
    },
    /// A connection answers a setting with another value than the one the store gives it.
    Setting {
        /// The setting, as SQLite names it.
        setting: &'static str,
        /// What the connection answered.
        answered: String,
        /// What the store gives it.
        given: String,
    },
    /// The volume that holds the file, or this user's quota on it, has no room for what the
    /// opening writes: SQLite answered `SQLITE_FULL`.
    Full,
}

impl fmt::Display for Unopened {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(error) => write!(formatter, "{error}"),
            Self::Version { holds, reads } => write!(
                formatter,
                "the file holds the store's schema at version {holds}, and the store reads \
                 version {reads}"
            ),
            Self::Setting {
                setting,
                answered,
                given,
            } => write!(
                formatter,
                "a connection answers `{setting}` as `{answered}`, where the store gives it \
                 `{given}`"
            ),
            Self::Full => formatter.write_str(
                "the volume that holds the file, or this user's quota on it, has no room for it",
            ),
        }
    }
}

impl std::error::Error for Unopened {}

impl From<Unopened> for Error {
    /// Returns what the port answers for a store not opened: what the store answered, a schema
    /// of another version as unreadable, and a setting not taken and a full volume as unavailable.
    fn from(unopened: Unopened) -> Self {
        match unopened {
            Unopened::Store(error) => error,
            Unopened::Version { .. } => Self::Unreadable,
            Unopened::Setting { .. } | Unopened::Full => Self::Unavailable,
        }
    }
}

/// Returns what a failure of SQLite answers where a store is made or opened: a full volume or
/// quota, where SQLite answered `SQLITE_FULL`, and otherwise what [`fault`] answers.
pub(crate) fn opening(error: rusqlite::Error) -> Unopened {
    if error.sqlite_error_code() == Some(ErrorCode::DiskFull) {
        Unopened::Full
    } else {
        Unopened::Store(fault(error))
    }
}

/// Returns what a failure of SQLite answers.
#[expect(
    clippy::needless_pass_by_value,
    reason = "`map_err` hands each failure over by value, and this is what it is handed to"
)]
pub(crate) fn fault(error: rusqlite::Error) -> Error {
    if matches!(
        error,
        rusqlite::Error::InvalidColumnType(..)
            | rusqlite::Error::FromSqlConversionFailure(..)
            | rusqlite::Error::IntegralValueOutOfRange(..)
    ) {
        Error::Unreadable
    } else {
        Error::Unavailable
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::types::Type;
    use rusqlite::{Error as Sqlite, ErrorCode, ffi};
    use store::Error;

    use super::fault;

    /// What does not read back is unreadable, and every other failure is unavailable.
    ///
    /// Scenario: failures of SQLite's binding built by hand, one for each kind the store meets:
    /// a column of another type, a value past its type's range, a database locked past the busy
    /// timeout, and a statement that fails.
    ///
    /// Expected behavior:
    /// - a column of another type and a value out of range answer `unreadable`;
    /// - a locked database and a failed statement answer `unavailable`.
    #[test]
    fn what_does_not_read_back_is_unreadable_and_every_other_failure_is_unavailable() {
        let locked = Sqlite::SqliteFailure(
            ffi::Error {
                code: ErrorCode::DatabaseBusy,
                extended_code: ffi::SQLITE_BUSY,
            },
            None,
        );

        let answered = [
            fault(Sqlite::InvalidColumnType(0, "era".to_owned(), Type::Text)),
            fault(Sqlite::IntegralValueOutOfRange(0, -1)),
            fault(locked),
            fault(Sqlite::InvalidQuery),
        ];

        assert_eq!(
            answered,
            [
                Error::Unreadable,
                Error::Unreadable,
                Error::Unavailable,
                Error::Unavailable
            ]
        );
    }
}
