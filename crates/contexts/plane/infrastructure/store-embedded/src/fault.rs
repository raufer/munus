// SPDX-License-Identifier: Apache-2.0
//! What a failure of SQLite answers: what it holds that does not read back as what was written
//! is [`Error::Unreadable`], and every other failure, a lock waited for past the busy timeout
//! among them, is [`Error::Unavailable`]. A failure inside a commit rolls the commit back, and a
//! failure of its last statement may or may not have landed it, as the port says.

use store::Error;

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
