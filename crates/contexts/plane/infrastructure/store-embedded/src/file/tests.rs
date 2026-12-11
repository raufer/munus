// SPDX-License-Identifier: Apache-2.0
//! How a connection on a file is opened: each setting a commit's flush rests on is read back and
//! compared exactly, and an opening that answers `SQLITE_BUSY` is made again, a bounded number of
//! times and on nothing else. The settings are held on files in a folder of the test's own.

use std::cell::Cell;
use std::time::Duration;

use kernel::shape::ledger::Time;
use rusqlite::{Connection, ErrorCode, ffi};
use store::{Cause, Code, Error};

use super::{Attempt, Unopened, again, connect, settings, settled};
use crate::scratch::Scratch;
use crate::{Clock, File};

/// A clock that stands at one time.
struct Still;

impl Clock for Still {
    fn now(&self) -> Time {
        Time(1)
    }
}

/// Returns the refusal of a setting: what a connection answered, and what the store gives it.
fn refused(setting: &'static str, answered: &str, given: &str) -> Result<(), Unopened> {
    Err(Unopened::Setting {
        setting,
        answered: answered.to_owned(),
        given: given.to_owned(),
    })
}

/// Returns how an opening ended, its connection left out.
fn ended(attempt: Result<Connection, Attempt>) -> Result<(), Unopened> {
    match attempt {
        Ok(_) => Ok(()),
        Err(Attempt::Refused(refused)) => Err(refused),
        Err(Attempt::Failed(failure)) => Err(Unopened::Store(crate::fault::fault(failure))),
    }
}

/// A connection that answers any setting of a commit's flush with another value is refused.
///
/// Scenario: in a folder of the test's own, a store made on a file in the write-ahead log, and a
/// file made by SQLite alone in its default journal. A connection on each is given the store's
/// settings and read back; what varies is the file and one setting given after the store's: none,
/// the synchronisation lowered to `NORMAL`, the busy timeout cut to 5 seconds. A handle's opening
/// is also asked of the file in the default journal.
///
/// Expected behavior:
/// - on the store's file with its settings alone, the connection is taken;
/// - on the file in the default journal, it is refused for `journal_mode`, answered as `delete`
///   where the store gives `wal`, and a handle's opening is refused alike;
/// - with the synchronisation lowered, it is refused for `synchronous`, answered as `1` where the
///   store gives `2`;
/// - with the busy timeout cut, it is refused for `busy_timeout`, answered as `5000` where the
///   store gives `10000`.
#[test]
fn a_connection_that_answers_a_setting_with_another_value_is_refused() {
    let scratch = Scratch::new("settings");
    let (store, plain) = (scratch.path("store.db"), scratch.path("plain.db"));
    drop(File::new(&store, Still).unwrap());
    Connection::open(&plain)
        .unwrap()
        .execute_batch("CREATE TABLE t (x INTEGER)")
        .unwrap();
    let on = |path| Connection::open(path).unwrap();

    let taken = ended(settled(on(&store), settings));
    let journal = ended(settled(on(&plain), settings));
    let handle = connect(&plain).map(drop);
    let synchronous = ended(settled(on(&store), |connection| {
        settings(connection)?;
        connection.pragma_update(None, "synchronous", "NORMAL")
    }));
    let busy = ended(settled(on(&store), |connection| {
        settings(connection)?;
        connection.busy_timeout(Duration::from_secs(5))
    }));

    assert_eq!(taken, Ok(()));
    assert_eq!(journal, refused("journal_mode", "delete", "wal"));
    assert_eq!(handle, refused("journal_mode", "delete", "wal"));
    assert_eq!(synchronous, refused("synchronous", "1", "2"));
    assert_eq!(busy, refused("busy_timeout", "5000", "10000"));
}

/// Returns SQLite's failure that a lock is held.
fn busy() -> Attempt {
    Attempt::Failed(rusqlite::Error::SqliteFailure(
        ffi::Error {
            code: ErrorCode::DatabaseBusy,
            extended_code: ffi::SQLITE_BUSY,
        },
        None,
    ))
}

/// An opening that answers `SQLITE_BUSY` is made again, three times in all, and on nothing else.
///
/// Scenario: openings scripted by hand, no file opened: one that answers `SQLITE_BUSY` twice and
/// then opens; one that always answers it; one that answers that the file cannot be opened; one
/// that answers `SQLITE_LOCKED`, the code a reader would take for the same thing as
/// `SQLITE_BUSY`, though it is a lock of this connection's own database and no wait clears it;
/// one refused for the schema's version; and one that answers `SQLITE_FULL`, a volume with no
/// room. Each counts how often it was made.
///
/// Expected behavior:
/// - the first opens, made three times;
/// - the second answers `unavailable`, made three times;
/// - the third answers `unusable`, a file that cannot be opened, named `SQLITE_CANTOPEN`, made
///   once;
/// - the fourth answers `unusable`, unexpected, named `SQLITE_LOCKED`, made once;
/// - the fifth answers its refusal, made once;
/// - the sixth answers a full volume, `Unopened::Full`, made once.
#[test]
fn an_opening_that_answers_busy_is_made_again_three_times_in_all_and_on_nothing_else() {
    let scripted = |busy_first: u32, then: fn() -> Result<u8, Attempt>| {
        let made = Cell::new(0);
        let opened = again(|| {
            made.set(made.get() + 1);
            if made.get() <= busy_first {
                Err(busy())
            } else {
                then()
            }
        });
        (opened, made.get())
    };
    let cannot = || {
        Err(Attempt::Failed(rusqlite::Error::SqliteFailure(
            ffi::Error {
                code: ErrorCode::CannotOpen,
                extended_code: ffi::SQLITE_CANTOPEN,
            },
            None,
        )))
    };
    let locked = || {
        Err(Attempt::Failed(rusqlite::Error::SqliteFailure(
            ffi::Error {
                code: ErrorCode::DatabaseLocked,
                extended_code: ffi::SQLITE_LOCKED,
            },
            None,
        )))
    };
    let older = || Err(Attempt::Refused(Unopened::Version { holds: 3, reads: 4 }));
    let full = || {
        Err(Attempt::Failed(rusqlite::Error::SqliteFailure(
            ffi::Error {
                code: ErrorCode::DiskFull,
                extended_code: ffi::SQLITE_FULL,
            },
            None,
        )))
    };

    let (unopenable, unexpected) = (
        Error::Unusable(Cause::Unopenable(Code::Sqlite("SQLITE_CANTOPEN"))),
        Error::Unusable(Cause::Unexpected(Code::Sqlite("SQLITE_LOCKED"))),
    );
    let found = [
        scripted(2, || Ok(7)),
        scripted(u32::MAX, || Ok(7)),
        scripted(0, cannot),
        scripted(0, locked),
        scripted(0, older),
        scripted(0, full),
    ];

    assert_eq!(
        found,
        [
            (Ok(7), 3),
            (Err(Unopened::Store(Error::Unavailable)), 3),
            (Err(Unopened::Store(unopenable)), 1),
            (Err(Unopened::Store(unexpected)), 1),
            (Err(Unopened::Version { holds: 3, reads: 4 }), 1),
            (Err(Unopened::Full), 1),
        ]
    );
}
