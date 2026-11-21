// SPDX-License-Identifier: Apache-2.0
//! The one write: a step committed in one `BEGIN IMMEDIATE` transaction, which takes the write
//! lock before its first read, so that what it checks is what it writes on.
//!
//! It checks in the port's order, and writes nothing on any answer but a landing: the era; the
//! space's head against the one the step expects; the signals the step rests on, which are not
//! built; then the step's form, one check at a time over the whole step: an entry, each entry
//! next, no time behind, no id recorded (§9, clauses 2, 3 and 9). A fact that carries a region or
//! a due time is not built either. Then it writes the entries and their content, the facts and
//! their rows by party, what the step adds to each measure, the seats whose head it advances, and
//! last the space's head, and commits. The era and the head are read here, and a read reads them
//! as a commit does.

use std::collections::BTreeSet;

use kernel::shape::ledger::{Bookmark, Generation, Revision, Space, Time};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use store::{Commit, Era, Error, Moved, Recorded, Step};

use crate::fault::fault;
use crate::keys::{self, natural, number};

/// Commits a step if its era is the store's and the space's head the one it expects.
pub(crate) fn commit(connection: &mut Connection, step: &Step) -> Result<Commit, Error> {
    let commit = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(fault)?;
    if era(&commit)? != step.era {
        return Err(Error::StaleEra);
    }
    let now = head(&commit, &step.space)?;
    if now.at != step.expected {
        return Ok(Commit::Moved(Moved::Head { now: now.at }));
    }
    if !step.signals.is_empty() {
        return Err(Error::NotBuilt);
    }
    let Some(last) = step.entries.last() else {
        return Err(Error::EmptyStep);
    };
    checked(&commit, step, &now)?;
    let keyed = step
        .facts
        .iter()
        .any(|fact| !fact.keys.regions.is_empty() || fact.keys.due.is_some());
    if keyed {
        return Err(Error::NotBuilt);
    }
    write(&commit, step, last.at)?;
    commit
        .execute(
            "INSERT INTO head (space, generation, revision, time) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (space) DO UPDATE SET generation = excluded.generation,
                 revision = excluded.revision, time = excluded.time",
            params![
                keys::space(&step.space),
                number(last.at.generation.0)?,
                number(last.at.revision.0)?,
                number(last.time.0)?
            ],
        )
        .map_err(fault)?;
    commit.commit().map_err(fault)?;
    Ok(Commit::Landed(last.at))
}

/// Checks the step's form after the head, one check at a time over the whole step: each entry
/// next, then no time behind, then no id recorded.
fn checked(commit: &Transaction<'_>, step: &Step, now: &Head) -> Result<(), Error> {
    let mut before = now.at;
    for entry in &step.entries {
        if !follows(before, entry.at) {
            return Err(Error::NotNext);
        }
        before = entry.at;
    }
    let mut time = now.time;
    for entry in &step.entries {
        if time.is_some_and(|last| entry.time < last) {
            return Err(Error::TimeBehind);
        }
        time = Some(entry.time);
    }
    if recorded(commit, &step.space, &step.entries)? {
        return Err(Error::IdRecorded);
    }
    Ok(())
}

/// Says whether an entry at `at` follows one at `before`: in the same generation at the next
/// revision, or at a later generation and any later revision (§1.1).
fn follows(before: Bookmark, at: Bookmark) -> bool {
    let next = before.revision.0.checked_add(1) == Some(at.revision.0);
    (at.generation == before.generation && next)
        || (at.generation > before.generation && at.revision > before.revision)
}

/// Says whether an entry's author already holds its id in the space, or holds it twice in the
/// step.
fn recorded(commit: &Transaction<'_>, space: &Space, entries: &[Recorded]) -> Result<bool, Error> {
    let mut held = commit
        .prepare("SELECT 1 FROM entry WHERE space = ?1 AND id = ?2 AND author = ?3")
        .map_err(fault)?;
    let mut seen = BTreeSet::new();
    for entry in entries {
        let author = keys::author(&entry.author);
        let ledger = held
            .exists(params![keys::space(space), entry.id.0, author])
            .map_err(fault)?;
        if ledger || !seen.insert((author, entry.id.0.as_str())) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Writes what a step holds but the head: its entries and their content, its facts and their
/// rows by party, what it adds to each measure and the seats whose head it advances.
fn write(commit: &Transaction<'_>, step: &Step, last: Bookmark) -> Result<(), Error> {
    let space = keys::space(&step.space);
    let revision = number(last.revision.0)?;
    let mut entry = commit
        .prepare(
            "INSERT INTO entry (space, revision, generation, time, author, id, written)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )
        .map_err(fault)?;
    let mut content = commit
        .prepare("INSERT INTO content (space, revision, content) VALUES (?1, ?2, ?3)")
        .map_err(fault)?;
    for made in &step.entries {
        let at = number(made.at.revision.0)?;
        entry
            .execute(params![
                space,
                at,
                number(made.at.generation.0)?,
                number(made.time.0)?,
                keys::author(&made.author),
                made.id.0,
                made.written
            ])
            .map_err(fault)?;
        content
            .execute(params![space, at, made.content])
            .map_err(fault)?;
    }
    facts(commit, step, revision)?;
    let mut measure = commit
        .prepare(
            "INSERT INTO measure (space, revision, place, measure, party_group, amount)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .map_err(fault)?;
    for (place, added) in step.measures.iter().enumerate() {
        measure
            .execute(params![
                space,
                revision,
                i64::try_from(place).map_err(|_| Error::NotBuilt)?,
                added.measure.name.0,
                keys::group(&added.group),
                added.amount
            ])
            .map_err(fault)?;
    }
    let mut advanced = commit
        .prepare(
            "INSERT INTO seat_head (space, seat, advanced) VALUES (?1, ?2, 1)
             ON CONFLICT (space, seat) DO UPDATE SET advanced = advanced + 1",
        )
        .map_err(fault)?;
    for seat in &step.heads {
        advanced
            .execute(params![space, keys::seat(seat)])
            .map_err(fault)?;
    }
    Ok(())
}

/// Writes each fact the step made or moved at its new state, and its rows by party in place of
/// the ones before.
fn facts(commit: &Transaction<'_>, step: &Step, revision: i64) -> Result<(), Error> {
    let space = keys::space(&step.space);
    let mut fact = commit
        .prepare(
            "INSERT INTO fact (space, id, written, revision) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (space, id) DO UPDATE SET written = excluded.written,
                 revision = excluded.revision",
        )
        .map_err(fault)?;
    let mut cleared = commit
        .prepare("DELETE FROM fact_party WHERE space = ?1 AND fact = ?2")
        .map_err(fault)?;
    let mut named = commit
        .prepare("INSERT OR IGNORE INTO fact_party (space, party, fact) VALUES (?1, ?2, ?3)")
        .map_err(fault)?;
    for moved in &step.facts {
        fact.execute(params![space, moved.id.0, moved.written, revision])
            .map_err(fault)?;
        cleared.execute(params![space, moved.id.0]).map_err(fault)?;
        for party in &moved.keys.parties {
            named
                .execute(params![space, keys::party(party), moved.id.0])
                .map_err(fault)?;
        }
    }
    Ok(())
}

/// Holds a space's head as the store keeps it: its bookmark, and the time of its last entry,
/// none for a space with no entry.
pub(crate) struct Head {
    /// The bookmark of its last entry, generation 0 and revision 0 for a space with no entry.
    pub(crate) at: Bookmark,
    /// The time of its last entry.
    pub(crate) time: Option<Time>,
}

/// Returns the store's era.
pub(crate) fn era(connection: &Connection) -> Result<Era, Error> {
    let era: i64 = connection
        .query_row("SELECT era FROM era", [], |row| row.get(0))
        .map_err(fault)?;
    Ok(Era(natural(era)?))
}

/// Returns a space's head.
pub(crate) fn head(connection: &Connection, space: &Space) -> Result<Head, Error> {
    let kept = connection
        .query_row(
            "SELECT generation, revision, time FROM head WHERE space = ?1",
            [keys::space(space)],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(fault)?;
    let Some((generation, revision, time)) = kept else {
        let empty = Bookmark {
            generation: Generation(0),
            revision: Revision(0),
        };
        return Ok(Head {
            at: empty,
            time: None,
        });
    };
    Ok(Head {
        at: Bookmark {
            generation: Generation(natural(generation)?),
            revision: Revision(natural(revision)?),
        },
        time: Some(Time(natural(time)?)),
    })
}

#[cfg(test)]
mod tests;
