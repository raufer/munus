// SPDX-License-Identifier: Apache-2.0
//! SQLite's result codes, each sorted into what the store answers (P33): unavailable where the
//! same call, made again after a pause, can succeed with nobody acting; otherwise the cause that
//! makes the store unusable, named by the code. An extended code is sorted and named on its own
//! where it is in [`CODES`], and by its primary code, its low eight bits, otherwise
//! (<https://www.sqlite.org/rescode.html>).

use rusqlite::ffi;
use std::ffi::c_int;
use store::{Cause, Code, Error};

/// What a result code answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sorted {
    /// Time clears it: a lock past its bound, the locking race of the write-ahead log, memory.
    Unavailable,
    /// The volume or the quota is full.
    Full,
    /// The file takes no writes.
    ReadOnly,
    /// The file is corrupt, or is no database.
    Corrupt,
    /// The file cannot be opened.
    Unopenable,
    /// The system failed an input or an output.
    Io,
    /// What the store never writes or asks for, or a call it never makes.
    Unexpected,
}

/// Names a code by its constant, so that each name is the constant's own.
macro_rules! sorted {
    ($($code:ident => $sorted:ident),* $(,)?) => {
        [$((ffi::$code, stringify!($code), Sorted::$sorted)),*]
    };
}

/// Every result code the store sorts, with its name and what it answers: each primary code that a
/// call can fail with, and each extended code SQLite defines.
pub(crate) const CODES: [(c_int, &str, Sorted); 100] = sorted![
    SQLITE_ERROR => Unexpected,
    SQLITE_INTERNAL => Unexpected,
    SQLITE_PERM => Unopenable,
    SQLITE_ABORT => Unexpected,
    SQLITE_BUSY => Unavailable,
    SQLITE_LOCKED => Unexpected,
    SQLITE_NOMEM => Unavailable,
    SQLITE_READONLY => ReadOnly,
    SQLITE_INTERRUPT => Unexpected,
    SQLITE_IOERR => Io,
    SQLITE_CORRUPT => Corrupt,
    SQLITE_NOTFOUND => Unexpected,
    SQLITE_FULL => Full,
    SQLITE_CANTOPEN => Unopenable,
    SQLITE_PROTOCOL => Unavailable,
    SQLITE_EMPTY => Unexpected,
    SQLITE_SCHEMA => Unexpected,
    SQLITE_TOOBIG => Unexpected,
    SQLITE_CONSTRAINT => Unexpected,
    SQLITE_MISMATCH => Unexpected,
    SQLITE_MISUSE => Unexpected,
    SQLITE_NOLFS => Io,
    SQLITE_AUTH => Unexpected,
    SQLITE_FORMAT => Unexpected,
    SQLITE_RANGE => Unexpected,
    SQLITE_NOTADB => Corrupt,
    SQLITE_NOTICE => Unexpected,
    SQLITE_WARNING => Unexpected,
    SQLITE_ROW => Unexpected,
    SQLITE_DONE => Unexpected,
    SQLITE_ABORT_ROLLBACK => Unexpected,
    SQLITE_AUTH_USER => Unexpected,
    SQLITE_BUSY_RECOVERY => Unavailable,
    SQLITE_BUSY_SNAPSHOT => Unavailable,
    SQLITE_BUSY_TIMEOUT => Unavailable,
    SQLITE_CANTOPEN_CONVPATH => Unopenable,
    SQLITE_CANTOPEN_DIRTYWAL => Unopenable,
    SQLITE_CANTOPEN_FULLPATH => Unopenable,
    SQLITE_CANTOPEN_ISDIR => Unopenable,
    SQLITE_CANTOPEN_NOTEMPDIR => Unopenable,
    SQLITE_CANTOPEN_SYMLINK => Unopenable,
    SQLITE_CONSTRAINT_CHECK => Unexpected,
    SQLITE_CONSTRAINT_COMMITHOOK => Unexpected,
    SQLITE_CONSTRAINT_DATATYPE => Unexpected,
    SQLITE_CONSTRAINT_FOREIGNKEY => Unexpected,
    SQLITE_CONSTRAINT_FUNCTION => Unexpected,
    SQLITE_CONSTRAINT_NOTNULL => Unexpected,
    SQLITE_CONSTRAINT_PINNED => Unexpected,
    SQLITE_CONSTRAINT_PRIMARYKEY => Unexpected,
    SQLITE_CONSTRAINT_ROWID => Unexpected,
    SQLITE_CONSTRAINT_TRIGGER => Unexpected,
    SQLITE_CONSTRAINT_UNIQUE => Unexpected,
    SQLITE_CONSTRAINT_VTAB => Unexpected,
    SQLITE_CORRUPT_INDEX => Corrupt,
    SQLITE_CORRUPT_SEQUENCE => Corrupt,
    SQLITE_CORRUPT_VTAB => Corrupt,
    SQLITE_IOERR_ACCESS => Io,
    SQLITE_IOERR_AUTH => Io,
    SQLITE_IOERR_BADKEY => Io,
    SQLITE_IOERR_BEGIN_ATOMIC => Io,
    SQLITE_IOERR_BLOCKED => Io,
    SQLITE_IOERR_CHECKRESERVEDLOCK => Io,
    SQLITE_IOERR_CLOSE => Io,
    SQLITE_IOERR_CODEC => Io,
    SQLITE_IOERR_COMMIT_ATOMIC => Io,
    SQLITE_IOERR_CONVPATH => Io,
    SQLITE_IOERR_CORRUPTFS => Corrupt,
    SQLITE_IOERR_DATA => Corrupt,
    SQLITE_IOERR_DELETE => Io,
    SQLITE_IOERR_DELETE_NOENT => Io,
    SQLITE_IOERR_DIR_CLOSE => Io,
    SQLITE_IOERR_DIR_FSYNC => Io,
    SQLITE_IOERR_FSTAT => Io,
    SQLITE_IOERR_FSYNC => Io,
    SQLITE_IOERR_GETTEMPPATH => Io,
    SQLITE_IOERR_IN_PAGE => Io,
    SQLITE_IOERR_LOCK => Io,
    SQLITE_IOERR_MMAP => Io,
    SQLITE_IOERR_NOMEM => Unavailable,
    SQLITE_IOERR_RDLOCK => Io,
    SQLITE_IOERR_READ => Io,
    SQLITE_IOERR_ROLLBACK_ATOMIC => Io,
    SQLITE_IOERR_SEEK => Io,
    SQLITE_IOERR_SHMLOCK => Io,
    SQLITE_IOERR_SHMMAP => Io,
    SQLITE_IOERR_SHMOPEN => Io,
    SQLITE_IOERR_SHMSIZE => Full,
    SQLITE_IOERR_SHORT_READ => Io,
    SQLITE_IOERR_TRUNCATE => Io,
    SQLITE_IOERR_UNLOCK => Io,
    SQLITE_IOERR_VNODE => Io,
    SQLITE_IOERR_WRITE => Io,
    SQLITE_LOCKED_SHAREDCACHE => Unexpected,
    SQLITE_LOCKED_VTAB => Unexpected,
    SQLITE_READONLY_CANTINIT => ReadOnly,
    SQLITE_READONLY_CANTLOCK => ReadOnly,
    SQLITE_READONLY_DBMOVED => ReadOnly,
    SQLITE_READONLY_DIRECTORY => ReadOnly,
    SQLITE_READONLY_RECOVERY => ReadOnly,
    SQLITE_READONLY_ROLLBACK => ReadOnly,
];

/// The name of a result code that no row of [`CODES`] holds, its primary code's none either.
const UNKNOWN: &str = "an unknown result code of SQLite";

/// Returns what the result code `code` answers, extended or primary: the row of its extended code
/// where [`CODES`] holds one, else of its primary code, else an unexpected failure.
pub(crate) fn sorted(code: c_int) -> Error {
    let row = |wanted: c_int| CODES.iter().find(|(held, _, _)| *held == wanted);
    match row(code).or_else(|| row(code & 0xff)) {
        Some((_, name, sorted)) => answered(*sorted, Code::Sqlite(name)),
        None => answered(Sorted::Unexpected, Code::Sqlite(UNKNOWN)),
    }
}

/// Returns what `sorted` answers, the cause named by `code`.
pub(crate) const fn answered(sorted: Sorted, code: Code) -> Error {
    let cause = match sorted {
        Sorted::Unavailable => return Error::Unavailable,
        Sorted::Full => Cause::Full(code),
        Sorted::ReadOnly => Cause::ReadOnly(code),
        Sorted::Corrupt => Cause::Corrupt(code),
        Sorted::Unopenable => Cause::Unopenable(code),
        Sorted::Io => Cause::Io(code),
        Sorted::Unexpected => Cause::Unexpected(code),
    };
    Error::Unusable(cause)
}
