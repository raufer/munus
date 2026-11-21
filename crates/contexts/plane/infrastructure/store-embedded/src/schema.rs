// SPDX-License-Identifier: Apache-2.0
//! The schema: the list of migrations, each applied once and in order, and the schema's version,
//! which SQLite keeps in the database's header as `user_version`: the number of migrations
//! applied.
//!
//! A migration on `main` never changes, because a file keeps what it made; a change to the schema
//! is a migration added at the end of the list. The first one makes:
//!
//! | Table | What it serves |
//! |---|---|
//! | `era` | the store's era, in one row: every read gives it, and a commit checks it first |
//! | `head` | each space's head, with the time of its last entry |
//! | `entry` | each entry: its keys and what the plane wrote of it; the index on the space, the id and the author is the record of an id, and serves the read by id; an entry is never updated or removed |
//! | `content` | each entry's content, kept apart |
//! | `fact` | each fact's present state |
//! | `fact_party` | the index by party: one row for each party a fact's envelope names |
//! | `measure` | what each step adds to a measure, which no call reads back yet |
//! | `seat_head` | how far each seat's head has advanced, which no call reads back yet |

use rusqlite::{Connection, TransactionBehavior};
use store::Error;

use crate::fault::fault;

/// The first migration: the ledger, its index rows, and what a step writes that no call reads.
const LEDGER: &str = "
CREATE TABLE era (one INTEGER PRIMARY KEY CHECK (one = 1), era INTEGER NOT NULL) STRICT;
INSERT INTO era (one, era) VALUES (1, 0);
CREATE TABLE head (
    space TEXT PRIMARY KEY, generation INTEGER NOT NULL, revision INTEGER NOT NULL,
    time INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
CREATE TABLE entry (
    space TEXT NOT NULL, revision INTEGER NOT NULL, generation INTEGER NOT NULL,
    time INTEGER NOT NULL, author TEXT NOT NULL, id TEXT NOT NULL, written BLOB NOT NULL,
    PRIMARY KEY (space, revision)
) STRICT, WITHOUT ROWID;
CREATE UNIQUE INDEX entry_id ON entry (space, id, author);
CREATE TRIGGER entry_never_changes BEFORE UPDATE ON entry
    BEGIN SELECT RAISE(ABORT, 'an entry never changes'); END;
CREATE TRIGGER entry_never_removed BEFORE DELETE ON entry
    BEGIN SELECT RAISE(ABORT, 'an entry is never removed'); END;
CREATE TABLE content (
    space TEXT NOT NULL, revision INTEGER NOT NULL, content BLOB NOT NULL,
    PRIMARY KEY (space, revision)
) STRICT, WITHOUT ROWID;
CREATE TABLE fact (
    space TEXT NOT NULL, id TEXT NOT NULL, written BLOB NOT NULL, revision INTEGER NOT NULL,
    PRIMARY KEY (space, id)
) STRICT, WITHOUT ROWID;
CREATE TABLE fact_party (
    space TEXT NOT NULL, party TEXT NOT NULL, fact TEXT NOT NULL,
    PRIMARY KEY (space, party, fact)
) STRICT, WITHOUT ROWID;
CREATE INDEX fact_party_fact ON fact_party (space, fact);
CREATE TABLE measure (
    space TEXT NOT NULL, revision INTEGER NOT NULL, place INTEGER NOT NULL,
    measure TEXT NOT NULL, party_group TEXT NOT NULL, amount INTEGER NOT NULL,
    PRIMARY KEY (space, revision, place)
) STRICT, WITHOUT ROWID;
CREATE TABLE seat_head (
    space TEXT NOT NULL, seat TEXT NOT NULL, advanced INTEGER NOT NULL,
    PRIMARY KEY (space, seat)
) STRICT, WITHOUT ROWID;
";

/// Every migration, in the order it is applied.
const MIGRATIONS: [&str; 1] = [LEDGER];

/// Makes the schema in a database that holds none: applies every migration and sets the
/// schema's version, in one transaction.
///
/// # Errors
///
/// [`Error::Unavailable`] when the database already holds a schema, which is a store's, or when
/// SQLite fails; nothing is made then.
pub(crate) fn make(connection: &mut Connection) -> Result<(), Error> {
    let made = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(fault)?;
    let version: i64 = made
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(fault)?;
    if version != 0 {
        return Err(Error::Unavailable);
    }
    for migration in MIGRATIONS {
        made.execute_batch(migration).map_err(fault)?;
    }
    let version = i64::try_from(MIGRATIONS.len()).map_err(|_| Error::Unavailable)?;
    made.pragma_update(None, "user_version", version)
        .map_err(fault)?;
    made.commit().map_err(fault)
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;
    use store::Error;

    use super::make;

    /// The schema's version is the number of migrations, and a schema is made once.
    ///
    /// Scenario: a database in memory that holds nothing has the schema made, and then is asked
    /// to make it again.
    ///
    /// Expected behavior:
    /// - after the first, `user_version` is 1, the one migration's number;
    /// - the second answers `unavailable`, and the version is still 1.
    #[test]
    fn the_schema_s_version_is_the_number_of_migrations_and_a_schema_is_made_once() {
        let mut connection = Connection::open_in_memory().unwrap();
        let version = |connection: &Connection| -> i64 {
            connection
                .query_row("PRAGMA user_version", [], |row| row.get(0))
                .unwrap()
        };

        let first = make(&mut connection);
        let after_first = version(&connection);
        let second = make(&mut connection);

        assert_eq!((first, after_first), (Ok(()), 1));
        assert_eq!((second, version(&connection)), (Err(Error::Unavailable), 1));
    }
}
