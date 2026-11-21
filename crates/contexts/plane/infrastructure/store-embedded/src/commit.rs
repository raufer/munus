// SPDX-License-Identifier: Apache-2.0
//! The one write: a step committed in one `BEGIN IMMEDIATE` transaction, which takes the write
//! lock before its first read, so that what it checks is what it writes on.
//!
//! Before any statement, each number the step names is held below 2^63, and a step that names a
//! greater one is refused whole. Then it checks in the port's order, and writes nothing on any
//! answer but a landing: the era, compared in the statement that reads the space's head; the
//! head against the one the step expects; each signal the step rests on, every changed one named
//! in the step's order; then the step's form, one check at a time over the whole step: an entry,
//! each entry next, no time behind, no id recorded (§9, clauses 2, 3 and 9). A fact that covers a
//! prefix or an interval of seats is not built. Then it writes the entries and their content, the
//! facts with their due times and their rows by party and by region, what the step adds to each
//! measure, the seats whose head it advances, and last the space's head, and commits.
//!
//! This store needs no fence in the statement that moves the head, because the write lock is
//! taken before the first read, so no writer comes between that read and the move; a store that
//! takes no lock first moves the head by a statement that matches the era and the expected head,
//! and finds whether it moved. The era and the head are read here, and a read reads them as a
//! commit does.

use std::collections::BTreeSet;

use kernel::shape::ledger::{Bookmark, Generation, Id, Revision, Signal, Space, Time};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use store::{Commit, Era, Error, Moved, Recorded, Step};

use crate::fault::fault;
use crate::keys::{self, natural, number};

/// The kept form of each region of each fact of a step, in the order of the facts.
type Regions = Vec<Vec<(String, String)>>;

/// Commits a step if its numbers are below 2^63, its era is the store's, the space's head the one
/// it expects and each signal it rests on unchanged.
pub(crate) fn commit(connection: &mut Connection, step: &Step) -> Result<Commit, Error> {
    committed(connection, step, |_| Ok(()), |_| Ok(()))
}

/// Commits a step as [`commit`] does, and runs two points of the crate's tests in its
/// transaction: `inside` right after the check of the era, before anything is written, where a
/// fault rolls the whole step back; and `written` once the step's rows are written and before the
/// space's head moves, where the kill harness's control with no journal holds its child. A
/// commit answers only once COMMIT has returned, and on a file that is once the step is flushed.
pub(crate) fn committed(
    connection: &mut Connection,
    step: &Step,
    inside: impl FnOnce(&Transaction<'_>) -> Result<(), Error>,
    written: impl FnOnce(&Transaction<'_>) -> Result<(), Error>,
) -> Result<Commit, Error> {
    bounded(step)?;
    let commit = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(fault)?;
    let (current, now) = era_and_head(&commit, &step.space, step.era)?;
    if !current {
        return Err(Error::StaleEra);
    }
    inside(&commit)?;
    if now.at != step.expected {
        return Ok(Commit::Moved(Moved::Head { now: now.at }));
    }
    let changed = changed(&commit, step)?;
    if !changed.is_empty() {
        return Ok(Commit::Moved(Moved::Signal { changed }));
    }
    let Some(last) = step.entries.last() else {
        return Err(Error::EmptyStep);
    };
    checked(&commit, step, &now)?;
    let regions = regions(step)?;
    write(&commit, step, last, &regions)?;
    written(&commit)?;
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

/// Holds each number a step names below 2^63: its era, the head it expects, each entry's
/// generation, revision and time, each guard's time and each fact's due time.
fn bounded(step: &Step) -> Result<(), Error> {
    let named = [
        step.era.0,
        step.expected.generation.0,
        step.expected.revision.0,
    ];
    let entries = step
        .entries
        .iter()
        .flat_map(|entry| [entry.at.generation.0, entry.at.revision.0, entry.time.0]);
    let guards = step.signals.iter().map(|guard| guard.at.0);
    let dues = step
        .facts
        .iter()
        .filter_map(|fact| fact.keys.due.map(|due| due.0));
    for each in named.into_iter().chain(entries).chain(guards).chain(dues) {
        number(each)?;
    }
    Ok(())
}

/// Returns whether the store's era is `era`, compared in the statement that reads the space's
/// head, and the head.
fn era_and_head(commit: &Transaction<'_>, space: &Space, era: Era) -> Result<(bool, Head), Error> {
    let (current, generation, revision, time): (bool, Option<i64>, Option<i64>, Option<i64>) =
        commit
            .query_row(
                "SELECT (SELECT era FROM era) = ?1, head.generation, head.revision, head.time
                 FROM (SELECT 1) LEFT JOIN head ON head.space = ?2",
                params![number(era.0)?, keys::space(space)],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .map_err(fault)?;
    let kept = generation
        .zip(revision)
        .zip(time)
        .map(|((generation, revision), time)| (generation, revision, time));
    Ok((current, standing(kept)?))
}

/// Returns each signal the step rests on whose last value is not the one it was read at, or
/// that has none, in the order the step names them. A guard carries the time of the value
/// alone, so two values of one signal kept at one time are one value to it.
fn changed(commit: &Transaction<'_>, step: &Step) -> Result<Vec<(Signal, Id)>, Error> {
    let mut last = commit
        .prepare("SELECT at FROM signal WHERE space = ?1 AND signal = ?2 AND about = ?3")
        .map_err(fault)?;
    let mut changed = Vec::new();
    for guard in &step.signals {
        let kept: Option<i64> = last
            .query_row(
                params![
                    keys::space(&step.space),
                    keys::signal(guard.signal),
                    guard.about.0
                ],
                |row| row.get(0),
            )
            .optional()
            .map_err(fault)?;
        if kept != Some(number(guard.at.0)?) {
            changed.push((guard.signal, guard.about.clone()));
        }
    }
    Ok(changed)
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

/// Returns the kept form of each region each fact covers, in the order of the facts.
///
/// # Errors
///
/// [`Error::NotBuilt`] when a fact covers a prefix or an interval of seats, whose overlap waits
/// for the kernel's own function of it.
fn regions(step: &Step) -> Result<Regions, Error> {
    step.facts
        .iter()
        .map(|fact| {
            fact.keys
                .regions
                .iter()
                .map(|region| keys::region(region).ok_or(Error::NotBuilt))
                .collect()
        })
        .collect()
}

/// Writes what a step holds but the head: its entries and their content, its facts with their
/// rows, what it adds to each measure and the seats whose head it advances.
fn write(
    commit: &Transaction<'_>,
    step: &Step,
    last: &Recorded,
    regions: &Regions,
) -> Result<(), Error> {
    let space = keys::space(&step.space);
    let (revision, time) = (number(last.at.revision.0)?, number(last.time.0)?);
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
    facts(commit, step, revision, regions)?;
    appended(commit, step, revision, time)?;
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

/// Writes what the step adds to each group of a measure, under the revision and at the time of
/// its last entry, in the order the step names them.
fn appended(commit: &Transaction<'_>, step: &Step, revision: i64, time: i64) -> Result<(), Error> {
    let mut appended = commit
        .prepare(
            "INSERT INTO appended (space, revision, place, measure, grouped, time, amount)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )
        .map_err(fault)?;
    for (place, added) in step.measures.iter().enumerate() {
        appended
            .execute(params![
                keys::space(&step.space),
                revision,
                i64::try_from(place).map_err(|_| Error::TooLarge)?,
                added.measure.name.0,
                keys::group(&added.group),
                time,
                added.amount
            ])
            .map_err(fault)?;
    }
    Ok(())
}

/// Writes each fact the step made or moved at its new state and due time, and its rows by party
/// and by region in place of the ones before.
fn facts(
    commit: &Transaction<'_>,
    step: &Step,
    revision: i64,
    regions: &Regions,
) -> Result<(), Error> {
    let space = keys::space(&step.space);
    let mut fact = commit
        .prepare(
            "INSERT INTO fact (space, id, written, revision, due) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (space, id) DO UPDATE SET written = excluded.written,
                 revision = excluded.revision, due = excluded.due",
        )
        .map_err(fault)?;
    let mut cleared = commit
        .prepare("DELETE FROM fact_party WHERE space = ?1 AND fact = ?2")
        .map_err(fault)?;
    let mut uncovered = commit
        .prepare("DELETE FROM fact_region WHERE space = ?1 AND fact = ?2")
        .map_err(fault)?;
    let mut named = commit
        .prepare("INSERT OR IGNORE INTO fact_party (space, party, fact) VALUES (?1, ?2, ?3)")
        .map_err(fault)?;
    let mut covered = commit
        .prepare(
            "INSERT OR IGNORE INTO fact_region (space, role, point, fact) VALUES (?1, ?2, ?3, ?4)",
        )
        .map_err(fault)?;
    for (moved, covers) in step.facts.iter().zip(regions) {
        let due = moved.keys.due.map(|due| number(due.0)).transpose()?;
        fact.execute(params![space, moved.id.0, moved.written, revision, due])
            .map_err(fault)?;
        cleared.execute(params![space, moved.id.0]).map_err(fault)?;
        uncovered
            .execute(params![space, moved.id.0])
            .map_err(fault)?;
        for party in &moved.keys.parties {
            named
                .execute(params![space, keys::party(party), moved.id.0])
                .map_err(fault)?;
        }
        for (role, point) in covers {
            covered
                .execute(params![space, role, point, moved.id.0])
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
    standing(kept)
}

/// Returns the head a space's kept row says, the head of a space with no entry where it has
/// none.
fn standing(kept: Option<(i64, i64, i64)>) -> Result<Head, Error> {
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
