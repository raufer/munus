// SPDX-License-Identifier: Apache-2.0
//! What each failure of SQLite answers: every result code the store sorts, run through the sorter
//! and held against a list of its own, by what it answers; what does not decode; and what the
//! driver finds itself. What a store answers where SQLite meets a cause for real, in `stored`.

mod stored;

use std::collections::BTreeSet;
use std::ffi::c_int;

use rusqlite::types::Type;
use rusqlite::{Error as Sqlite, ffi};
use store::{Cause, Code, Error};

use super::codes::CODES;
use super::fault;

/// Names each code by its constant.
macro_rules! named {
    ($($code:ident),* $(,)?) => {
        &[$((ffi::$code, stringify!($code))),*]
    };
}

/// The codes that time clears: a lock past its bound, the locking race, memory.
const UNAVAILABLE: &[(c_int, &str)] = named![
    SQLITE_BUSY,
    SQLITE_NOMEM,
    SQLITE_PROTOCOL,
    SQLITE_BUSY_RECOVERY,
    SQLITE_BUSY_SNAPSHOT,
    SQLITE_BUSY_TIMEOUT,
    SQLITE_IOERR_NOMEM,
];

/// The codes of a full volume or quota.
const FULL: &[(c_int, &str)] = named![SQLITE_FULL, SQLITE_IOERR_SHMSIZE];

/// The codes of a file that takes no writes.
const READ_ONLY: &[(c_int, &str)] = named![
    SQLITE_READONLY,
    SQLITE_READONLY_CANTINIT,
    SQLITE_READONLY_CANTLOCK,
    SQLITE_READONLY_DBMOVED,
    SQLITE_READONLY_DIRECTORY,
    SQLITE_READONLY_RECOVERY,
    SQLITE_READONLY_ROLLBACK,
];

/// The codes of a file that is corrupt, or no database.
const CORRUPT: &[(c_int, &str)] = named![
    SQLITE_CORRUPT,
    SQLITE_NOTADB,
    SQLITE_CORRUPT_INDEX,
    SQLITE_CORRUPT_SEQUENCE,
    SQLITE_CORRUPT_VTAB,
    SQLITE_IOERR_CORRUPTFS,
    SQLITE_IOERR_DATA,
];

/// The codes of a file that cannot be opened.
const UNOPENABLE: &[(c_int, &str)] = named![
    SQLITE_PERM,
    SQLITE_CANTOPEN,
    SQLITE_CANTOPEN_CONVPATH,
    SQLITE_CANTOPEN_DIRTYWAL,
    SQLITE_CANTOPEN_FULLPATH,
    SQLITE_CANTOPEN_ISDIR,
    SQLITE_CANTOPEN_NOTEMPDIR,
    SQLITE_CANTOPEN_SYMLINK,
];

/// The codes of an input or an output the system failed.
const IO: &[(c_int, &str)] = named![
    SQLITE_IOERR,
    SQLITE_NOLFS,
    SQLITE_IOERR_ACCESS,
    SQLITE_IOERR_AUTH,
    SQLITE_IOERR_BADKEY,
    SQLITE_IOERR_BEGIN_ATOMIC,
    SQLITE_IOERR_BLOCKED,
    SQLITE_IOERR_CHECKRESERVEDLOCK,
    SQLITE_IOERR_CLOSE,
    SQLITE_IOERR_CODEC,
    SQLITE_IOERR_COMMIT_ATOMIC,
    SQLITE_IOERR_CONVPATH,
    SQLITE_IOERR_DELETE,
    SQLITE_IOERR_DELETE_NOENT,
    SQLITE_IOERR_DIR_CLOSE,
    SQLITE_IOERR_DIR_FSYNC,
    SQLITE_IOERR_FSTAT,
    SQLITE_IOERR_FSYNC,
    SQLITE_IOERR_GETTEMPPATH,
    SQLITE_IOERR_IN_PAGE,
    SQLITE_IOERR_LOCK,
    SQLITE_IOERR_MMAP,
    SQLITE_IOERR_RDLOCK,
    SQLITE_IOERR_READ,
    SQLITE_IOERR_ROLLBACK_ATOMIC,
    SQLITE_IOERR_SEEK,
    SQLITE_IOERR_SHMLOCK,
    SQLITE_IOERR_SHMMAP,
    SQLITE_IOERR_SHMOPEN,
    SQLITE_IOERR_SHORT_READ,
    SQLITE_IOERR_TRUNCATE,
    SQLITE_IOERR_UNLOCK,
    SQLITE_IOERR_VNODE,
    SQLITE_IOERR_WRITE,
];

/// The codes of what the store never writes or asks for, or a call it never makes.
const UNEXPECTED: &[(c_int, &str)] = named![
    SQLITE_ERROR,
    SQLITE_INTERNAL,
    SQLITE_ABORT,
    SQLITE_LOCKED,
    SQLITE_INTERRUPT,
    SQLITE_NOTFOUND,
    SQLITE_EMPTY,
    SQLITE_SCHEMA,
    SQLITE_TOOBIG,
    SQLITE_CONSTRAINT,
    SQLITE_MISMATCH,
    SQLITE_MISUSE,
    SQLITE_AUTH,
    SQLITE_FORMAT,
    SQLITE_RANGE,
    SQLITE_NOTICE,
    SQLITE_WARNING,
    SQLITE_ROW,
    SQLITE_DONE,
    SQLITE_ABORT_ROLLBACK,
    SQLITE_AUTH_USER,
    SQLITE_CONSTRAINT_CHECK,
    SQLITE_CONSTRAINT_COMMITHOOK,
    SQLITE_CONSTRAINT_DATATYPE,
    SQLITE_CONSTRAINT_FOREIGNKEY,
    SQLITE_CONSTRAINT_FUNCTION,
    SQLITE_CONSTRAINT_NOTNULL,
    SQLITE_CONSTRAINT_PINNED,
    SQLITE_CONSTRAINT_PRIMARYKEY,
    SQLITE_CONSTRAINT_ROWID,
    SQLITE_CONSTRAINT_TRIGGER,
    SQLITE_CONSTRAINT_UNIQUE,
    SQLITE_CONSTRAINT_VTAB,
    SQLITE_LOCKED_SHAREDCACHE,
    SQLITE_LOCKED_VTAB,
];

/// A list of codes, with the cause each is sorted into.
type Listed = (&'static [(c_int, &'static str)], fn(Code) -> Cause);

/// A failure of SQLite with the result code `code`.
fn failed(code: c_int) -> Sqlite {
    Sqlite::SqliteFailure(ffi::Error::new(code), None)
}

/// Every result code the store sorts answers what its list says, named by its constant, and the
/// lists hold every code the table sorts.
///
/// Scenario: every result code of the store's table, each run through the sorter as a failure of
/// SQLite; each held against seven lists of its own, one for each answer.
///
/// Expected behavior:
/// - the codes of a lock past its bound, of the locking race and of memory answer `unavailable`;
/// - each other answers `unusable` for its list's cause, named by its constant: a full volume
///   (`SQLITE_FULL`, `SQLITE_IOERR_SHMSIZE`), a read-only file, a corrupt file, one that cannot be
///   opened, an input or output that failed, and what the store never meets;
/// - the lists hold the table's hundred codes, each once.
#[test]
fn every_code_the_store_sorts_answers_what_its_list_says() {
    let causes: [Listed; 6] = [
        (FULL, Cause::Full),
        (READ_ONLY, Cause::ReadOnly),
        (CORRUPT, Cause::Corrupt),
        (UNOPENABLE, Cause::Unopenable),
        (IO, Cause::Io),
        (UNEXPECTED, Cause::Unexpected),
    ];
    let mut expected: Vec<(c_int, Error)> = (UNAVAILABLE.iter())
        .map(|(code, _)| (*code, Error::Unavailable))
        .collect();
    for (codes, cause) in causes {
        expected.extend(
            (codes.iter()).map(|(code, name)| (*code, Error::Unusable(cause(Code::Sqlite(name))))),
        );
    }

    let answered: Vec<(c_int, Error)> = (expected.iter())
        .map(|(code, _)| (*code, fault(failed(*code))))
        .collect();

    assert_eq!(answered, expected);
    let listed: BTreeSet<c_int> = expected.iter().map(|(code, _)| *code).collect();
    let sorted: BTreeSet<c_int> = CODES.iter().map(|(code, _, _)| *code).collect();
    assert_eq!((listed, expected.len()), (sorted, CODES.len()));
}

/// An extended code the table does not hold answers as its primary code, named by it; a code
/// whose primary code it does not hold is unexpected; and a code given with the statement it
/// refused answers as the code.
///
/// Scenario: an extended code of `SQLITE_IOERR` that SQLite does not define, 99 above it; the code
/// 77, which names no primary code; and `SQLITE_FULL` given as a failure of a statement's input.
///
/// Expected behavior:
/// - the first answers `unusable`, an input or output, named `SQLITE_IOERR`;
/// - the second answers `unusable`, unexpected, named as an unknown code;
/// - the third answers `unusable`, a full volume, named `SQLITE_FULL`.
#[test]
fn a_code_the_table_does_not_hold_answers_as_its_primary_code() {
    let input = Sqlite::SqlInputError {
        error: ffi::Error::new(ffi::SQLITE_FULL),
        msg: String::new(),
        sql: String::new(),
        offset: 0,
    };

    let answered = [
        fault(failed(ffi::SQLITE_IOERR | (99 << 8))),
        fault(failed(77)),
        fault(input),
    ];

    assert_eq!(
        answered,
        [
            Error::Unusable(Cause::Io(Code::Sqlite("SQLITE_IOERR"))),
            Error::Unusable(Cause::Unexpected(Code::Sqlite(
                "an unknown result code of SQLite"
            ))),
            Error::Unusable(Cause::Full(Code::Sqlite("SQLITE_FULL"))),
        ]
    );
}

/// What does not decode is unreadable, and a failure the driver finds itself is unexpected, named
/// by the driver.
///
/// Scenario: failures of SQLite's driver built by hand: a column of another type, a value past
/// its type's range, a text that is no UTF-8, a query that found no row, and a query that is
/// none.
///
/// Expected behavior:
/// - the first three answer `unreadable`;
/// - the query with no row answers `unusable`, unexpected, named `QueryReturnedNoRows`;
/// - the query that is none answers `unusable`, unexpected, named `InvalidQuery`.
#[test]
fn what_does_not_decode_is_unreadable_and_what_the_driver_finds_is_unexpected() {
    let not_utf_8 = String::from_utf8(vec![0xff]).unwrap_err().utf8_error();

    let answered = [
        fault(Sqlite::InvalidColumnType(0, "era".to_owned(), Type::Text)),
        fault(Sqlite::IntegralValueOutOfRange(0, -1)),
        fault(Sqlite::Utf8Error(0, not_utf_8)),
        fault(Sqlite::QueryReturnedNoRows),
        fault(Sqlite::InvalidQuery),
    ];

    assert_eq!(
        answered,
        [
            Error::Unreadable,
            Error::Unreadable,
            Error::Unreadable,
            Error::Unusable(Cause::Unexpected(Code::Driver("QueryReturnedNoRows"))),
            Error::Unusable(Cause::Unexpected(Code::Driver("InvalidQuery"))),
        ]
    );
}
