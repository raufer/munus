// SPDX-License-Identifier: Apache-2.0
//! What a failure of SQLite answers: what it holds that does not read back as what was written
//! is [`Error::Unreadable`]; a failure SQLite gives a result code for is what `codes` sorts it
//! into, [`Error::Unavailable`] where time clears it, a lock waited for past the busy timeout
//! among them, and else [`Error::Unusable`] for its cause, named by the code; and a failure the
//! driver finds itself is unexpected. A failure inside a commit rolls the commit back, and a
//! failure of its last statement may or may not have landed it, as the port says. Where a store
//! is made or opened, why it was not is [`Unopened`], and a full volume is named there,
//! [`Unopened::Full`], since the change that clears it is the volume's.

mod codes;

use std::fmt;

use rusqlite::ErrorCode;
use store::{Cause, Code, Error};

use self::codes::{Sorted, answered, sorted};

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
    /// of another version as unreadable, a setting not taken as unavailable, and a full volume as
    /// unusable, named by SQLite's `SQLITE_FULL`, the one code it is named from.
    fn from(unopened: Unopened) -> Self {
        match unopened {
            Unopened::Store(error) => error,
            Unopened::Version { .. } => Self::Unreadable,
            Unopened::Setting { .. } => Self::Unavailable,
            Unopened::Full => Self::Unusable(Cause::Full(Code::Sqlite("SQLITE_FULL"))),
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

/// Returns what a failure of SQLite answers: unreadable where what was read does not decode, what
/// its result code is sorted into, and unexpected for a failure the driver finds itself, named by
/// it.
#[expect(
    clippy::needless_pass_by_value,
    reason = "`map_err` hands each failure over by value, and this is what it is handed to"
)]
pub(crate) fn fault(error: rusqlite::Error) -> Error {
    if let rusqlite::Error::SqliteFailure(failure, _)
    | rusqlite::Error::SqlInputError { error: failure, .. } = &error
    {
        return sorted(failure.extended_code);
    }
    if matches!(
        error,
        rusqlite::Error::InvalidColumnType(..)
            | rusqlite::Error::FromSqlConversionFailure(..)
            | rusqlite::Error::IntegralValueOutOfRange(..)
            | rusqlite::Error::Utf8Error(..)
    ) {
        return Error::Unreadable;
    }
    answered(Sorted::Unexpected, Code::Driver(driven(&error)))
}

/// Returns the driver's name for a failure it found itself.
const fn driven(failure: &rusqlite::Error) -> &'static str {
    match failure {
        rusqlite::Error::QueryReturnedNoRows => "QueryReturnedNoRows",
        rusqlite::Error::QueryReturnedMoreThanOneRow => "QueryReturnedMoreThanOneRow",
        rusqlite::Error::ExecuteReturnedResults => "ExecuteReturnedResults",
        rusqlite::Error::StatementChangedRows(_) => "StatementChangedRows",
        rusqlite::Error::InvalidColumnIndex(_) => "InvalidColumnIndex",
        rusqlite::Error::InvalidColumnName(_) => "InvalidColumnName",
        rusqlite::Error::InvalidParameterName(_) => "InvalidParameterName",
        rusqlite::Error::InvalidParameterCount(..) => "InvalidParameterCount",
        rusqlite::Error::ToSqlConversionFailure(_) => "ToSqlConversionFailure",
        rusqlite::Error::NulError(_) => "NulError",
        rusqlite::Error::InvalidPath(_) => "InvalidPath",
        rusqlite::Error::InvalidQuery => "InvalidQuery",
        rusqlite::Error::MultipleStatement => "MultipleStatement",
        rusqlite::Error::SqliteSingleThreadedMode => "SqliteSingleThreadedMode",
        rusqlite::Error::InvalidDatabaseIndex(_) => "InvalidDatabaseIndex",
        rusqlite::Error::UnwindingPanic => "UnwindingPanic",
        rusqlite::Error::Empty => "Empty",
        rusqlite::Error::SqliteFailure(..)
        | rusqlite::Error::SqlInputError { .. }
        | rusqlite::Error::FromSqlConversionFailure(..)
        | rusqlite::Error::IntegralValueOutOfRange(..)
        | rusqlite::Error::Utf8Error(..)
        | rusqlite::Error::InvalidColumnType(..)
        | _ => "a failure of its own",
    }
}

#[cfg(test)]
mod tests;
