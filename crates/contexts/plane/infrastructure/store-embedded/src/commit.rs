// SPDX-License-Identifier: Apache-2.0
//! The one write: a step committed in one `BEGIN IMMEDIATE` transaction, which takes the write
//! lock before its first read, so that what it checks is what it writes on.
//!
//! Before any statement, each number the step names is held below 2^63, the first and last
//! point of an interval a fact covers among them, and a step that names a greater one is refused
//! whole. Then it checks in the port's order, and writes nothing on any answer but a landing: the
//! era, compared in the statement that reads the space's head; the head against the one the step
//! expects; each signal the step rests on, by its time and then by its value, every changed one
//! named in the step's order; each turn it writes over the turn it was read at; then the
//! step's form, one check at a time over the whole step: an entry, each entry next, no time
//! behind, no id recorded, no fact made twice (§1.1; §9, clauses 2, 3 and 9). Then it writes the
//! entries and their content, the facts with their due times, their rows by party and what each covers (`cover`), what each counts in, what the
//! step adds to each measure, what it serves to each seat's head, the work under a hold it is,
//! which moves the hold's due time, the regions its facts are first keyed at, its turns (`turns`),
//! and last the space's head, and commits. The bound, the rows a fact covers, the head as a store keeps it and the checks of the
//! step's form but the id recorded and the fact made twice are the port's `kept::form`, which
//! every store shares.
//!
//! This store needs no fence in the statement that moves the head, because the write lock is
//! taken before the first read, so no writer comes between that read and the move; a store that
//! takes no lock first moves the head by a statement that matches the era and the expected head,
//! and finds whether it moved. The era and the head are read here, and a read reads them as a
//! commit does.

use kernel::shape::ledger::{Id, Signal, Space};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use store::kept::form::{self, Head, bounded, standing};
use store::{Commit, Era, Error, Fact, Moved, Recorded, Step};

use crate::cover::{Cover, Covering};
use crate::fault::fault;
use crate::keys::{self, natural, number};
use crate::turns;

/// The rows of each region of each fact of a step, in the order of the facts.
type Regions = Vec<Vec<Cover>>;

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
    let regions = form::regions(step)?;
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
    let mut changed = changed(&commit, step)?;
    changed.extend(revalued(&commit, step)?);
    if !changed.is_empty() {
        return Ok(Commit::Moved(Moved::Signal { changed }));
    }
    let turned = turns::moved(&commit, &step.space, &step.turns)?;
    if !turned.is_empty() {
        return Ok(Commit::Moved(Moved::Turn { changed: turned }));
    }
    let last = form::checked(step, &now)?;
    if recorded(&commit, &step.space, &step.entries)? {
        return Err(Error::IdRecorded);
    }
    if made_twice(&commit, &step.space, &step.facts)? {
        return Err(Error::MadeTwice);
    }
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

/// Returns each signal whose last value the step rests on by its bytes and that is not those bytes,
/// or is one where none was read, in the order the step names them.
fn revalued(commit: &Transaction<'_>, step: &Step) -> Result<Vec<(Signal, Id)>, Error> {
    let mut value = commit
        .prepare("SELECT value FROM signal WHERE space = ?1 AND signal = ?2 AND about = ?3")
        .map_err(fault)?;
    let mut changed = Vec::new();
    for over in &step.values {
        let kept: Option<Vec<u8>> = value
            .query_row(
                params![
                    keys::space(&step.space),
                    keys::signal(over.signal),
                    over.about.0
                ],
                |row| row.get(0),
            )
            .optional()
            .map_err(fault)?;
        if kept != over.read {
            changed.push((over.signal, over.about.clone()));
        }
    }
    Ok(changed)
}

/// Says whether an entry's author already holds its id in the space, from an earlier step: the
/// entries the step holds under one author and id are one act's, and only the first, which
/// opens it, is looked for (§9, clause 3).
fn recorded(commit: &Transaction<'_>, space: &Space, entries: &[Recorded]) -> Result<bool, Error> {
    let mut held = commit
        .prepare("SELECT 1 FROM entry WHERE space = ?1 AND id = ?2 AND author = ?3")
        .map_err(fault)?;
    let opening = (entries.iter().zip(form::places(entries))).filter(|(_, place)| *place == 0);
    for (entry, _) in opening {
        let author = keys::author(&entry.author);
        if held
            .exists(params![keys::space(space), entry.id.0, author])
            .map_err(fault)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Says whether a fact the step makes is under an id that already names a fact of the space: an
/// id names one thing, and a fact the step moves is written in place of the one before (§1.1; §9,
/// clause 3).
fn made_twice(commit: &Transaction<'_>, space: &Space, facts: &[Fact]) -> Result<bool, Error> {
    let mut held = commit
        .prepare("SELECT 1 FROM fact WHERE space = ?1 AND id = ?2")
        .map_err(fault)?;
    for made in facts.iter().filter(|fact| fact.made) {
        if held
            .exists(params![keys::space(space), made.id.0])
            .map_err(fault)?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Writes what a step holds but the head: its entries and their content, its facts with their
/// rows, what it adds to each measure, what it serves, the work it is, the regions its facts are
/// first keyed at, and its turns.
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
    for (made, place) in step.entries.iter().zip(form::places(&step.entries)) {
        let at = number(made.at.revision.0)?;
        entry
            .execute(params![
                space,
                at,
                number(made.at.generation.0)?,
                number(made.time.0)?,
                keys::entry_author(&made.author, place),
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
    counted(commit, step)?;
    served(commit, step)?;
    worked(commit, step, revision)?;
    begun(commit, step)?;
    turns::write(
        commit,
        &step.space,
        step.turns.iter().map(|over| &over.turn),
    )
}

/// Writes what each fact of the step counts in, in place of what it counted in before.
fn counted(commit: &Transaction<'_>, step: &Step) -> Result<(), Error> {
    let space = keys::space(&step.space);
    let mut cleared = commit
        .prepare("DELETE FROM counted WHERE space = ?1 AND fact = ?2")
        .map_err(fault)?;
    let mut counts = commit
        .prepare(
            "INSERT INTO counted (space, measure, grouped, fact, once, since)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (space, measure, grouped, fact, once)
             DO UPDATE SET since = max(since, excluded.since)",
        )
        .map_err(fault)?;
    for fact in &step.facts {
        cleared.execute(params![space, fact.id.0]).map_err(fault)?;
        for each in &fact.keys.counts {
            counts
                .execute(params![
                    space,
                    each.measure.name.0,
                    keys::group(&each.group),
                    fact.id.0,
                    each.once.0,
                    number(each.since.0)?
                ])
                .map_err(fault)?;
        }
    }
    Ok(())
}

/// Writes what the step serves, each item at the next place of its seat's head, which the seat's
/// count gives as the step advances it, in the order the step serves them.
fn served(commit: &Transaction<'_>, step: &Step) -> Result<(), Error> {
    let space = keys::space(&step.space);
    let mut advanced = commit
        .prepare(
            "INSERT INTO seat_head (space, seat, advanced) VALUES (?1, ?2, 1)
             ON CONFLICT (space, seat) DO UPDATE SET advanced = advanced + 1
             RETURNING advanced",
        )
        .map_err(fault)?;
    let mut item = commit
        .prepare("INSERT INTO served (space, seat, place, word, fact) VALUES (?1, ?2, ?3, ?4, ?5)")
        .map_err(fault)?;
    for given in &step.heads {
        let seat = keys::seat(&given.seat);
        let place: i64 = advanced
            .query_row(params![space, seat], |row| row.get(0))
            .map_err(fault)?;
        item.execute(params![
            space,
            seat,
            place,
            keys::item(given.word),
            given.fact.0
        ])
        .map_err(fault)?;
    }
    Ok(())
}

/// Writes the work the step is, in place of the last under its hold; where the space holds the
/// hold as a fact, its due time becomes the work's and the step becomes its last move, after the
/// step's own facts are written (§3.2).
fn worked(commit: &Transaction<'_>, step: &Step, revision: i64) -> Result<(), Error> {
    let Some(work) = &step.worked else {
        return Ok(());
    };
    let space = keys::space(&step.space);
    commit
        .execute(
            "INSERT INTO worked (space, hold, at) VALUES (?1, ?2, ?3)
             ON CONFLICT (space, hold) DO UPDATE SET at = excluded.at",
            params![space, work.hold.0, number(work.at.0)?],
        )
        .map_err(fault)?;
    let due = work.due.map(|due| number(due.0)).transpose()?;
    commit
        .execute(
            "UPDATE fact SET due = ?3, revision = ?4 WHERE space = ?1 AND id = ?2",
            params![space, work.hold.0, due, revision],
        )
        .map_err(fault)?;
    Ok(())
}

/// Writes each region a fact of the step is keyed at, for that fact, once: a fact keyed again at
/// a region it was keyed at before adds nothing.
fn begun(commit: &Transaction<'_>, step: &Step) -> Result<(), Error> {
    let space = keys::space(&step.space);
    let mut keyed = commit
        .prepare("INSERT OR IGNORE INTO begun (space, region, fact) VALUES (?1, ?2, ?3)")
        .map_err(fault)?;
    for fact in &step.facts {
        for region in &fact.keys.regions {
            keyed
                .execute(params![space, keys::region(region), fact.id.0])
                .map_err(fault)?;
        }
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
    let mut named = commit
        .prepare("INSERT OR IGNORE INTO fact_party (space, party, fact) VALUES (?1, ?2, ?3)")
        .map_err(fault)?;
    let mut covering = Covering::on(commit)?;
    for (moved, covers) in step.facts.iter().zip(regions) {
        let due = moved.keys.due.map(|due| number(due.0)).transpose()?;
        fact.execute(params![space, moved.id.0, moved.written, revision, due])
            .map_err(fault)?;
        cleared.execute(params![space, moved.id.0]).map_err(fault)?;
        for party in &moved.keys.parties {
            named
                .execute(params![space, keys::party(party), moved.id.0])
                .map_err(fault)?;
        }
        covering.write(space, &moved.id.0, covers)?;
    }
    Ok(())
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

#[cfg(test)]
mod tests;
