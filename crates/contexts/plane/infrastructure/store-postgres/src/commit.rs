// SPDX-License-Identifier: Apache-2.0
//! The one write: a step committed in one short `READ COMMITTED` transaction of two flights, on the
//! row of the space's head.
//!
//! Before any statement, each number the step names is held below 2^63, the first and last point
//! of an interval a fact covers among them, and a step that names a greater one is refused whole.
//! The first flight opens the transaction and moves the head from the one the step expects to the
//! bookmark of its last entry: an update that matches only the expected generation and revision,
//! or, from the empty head, an insert that does nothing where a head stands. A second writer on the
//! same head waits on its row, finds no row to update once the first commits, and is told the head
//! moved; no lock of the session and no advisory lock is taken. Then, each statement after the move
//! and so after any wait on it: the era, with the head as it stands and the time of the entry the
//! step follows; each signal the step rests on, `FOR SHARE`, so that no keep changes it before the
//! commit ends; whether an author already holds an id of the step; and, where the step makes a
//! fact, whether one is under an id that already names a fact.
//!
//! The checks are then made in the port's order on what the flight read: the era, the head, each
//! signal, every changed one named in the step's order, and the step's form, one check at a time
//! over the whole step: an entry, each entry next, no time behind, no id recorded, no fact made
//! twice (§1.1; §9, clauses 2, 3 and 9). The bound, the rows a fact covers, the head as a store
//! keeps it and the checks of the step's form but the id recorded and the fact made twice are the
//! port's `kept::form`, which every store shares. On any answer but a landing the transaction is
//! rolled back, and nothing is written.
//!
//! The second flight writes the step, a statement a table over arrays: the entries and their
//! content, the facts with their due times, a fact named twice at its last state, their rows by
//! party and what each covers, and what the step adds to each measure; then `COMMIT`. A statement that fails aborts the transaction, so its `COMMIT` rolls it
//! back, and the commit answers that the store is unavailable. A commit answers only once `COMMIT`
//! has returned, which the settings read back at every connection make once the step is flushed.

use std::collections::BTreeMap;

use kernel::shape::ledger::{Bookmark, Generation, Id, Revision, Signal, Time};
use store::kept::form::{self, Head, bounded, standing};
use store::kept::keys::{self, natural, number};
use store::{Commit, Era, Error, Moved, Recorded, Step};
use tokio_postgres::types::{ToSql, Type};
use tokio_postgres::{Client, Row};

use crate::Postgres;
use crate::fault::{column, fault};
use crate::flight::{Open, all, fixed, typed};

mod written;

/// The head of a space with no entry, from which a step moves the head by an insert.
const EMPTY: Bookmark = Bookmark {
    generation: Generation(0),
    revision: Revision(0),
};

/// The opening of a commit's transaction, with how long a statement waits for a lock: fixed text,
/// no value in it. A restore and an import open theirs so too.
pub(crate) const BEGIN: &str =
    "BEGIN ISOLATION LEVEL READ COMMITTED; SET LOCAL lock_timeout = '10s'";

/// Moves a space's head from the empty head: nothing where a head stands.
const FIRST: &str =
    "INSERT INTO {s}.head (space, generation, revision, time) VALUES ($1, $2, $3, $4)
    ON CONFLICT (space) DO NOTHING RETURNING 1";

/// Moves a space's head from the one a step expects, its generation and revision both.
const MOVE: &str = "UPDATE {s}.head SET generation = $2, revision = $3, time = $4
    WHERE space = $1 AND generation = $5 AND revision = $6 RETURNING 1";

/// The era, the space's head as it stands, and the time of the entry at the revision the step
/// follows.
const LOOK: &str = "SELECT era.era, head.generation, head.revision, head.time,
        (SELECT time FROM {s}.entry WHERE space = $1 AND revision = $2)
    FROM {s}.era LEFT JOIN {s}.head ON head.space = $1";

/// The last value of each signal a step rests on that has one, held until the commit ends.
const GUARDS: &str = "SELECT signal, about, at FROM {s}.signal
    WHERE space = $1 AND (signal, about) IN (SELECT * FROM unnest($2::bytea[], $3::bytea[]))
    FOR SHARE";

/// Whether an author already holds an id of a step's entries.
const IDS: &str = "SELECT EXISTS (SELECT 1 FROM {s}.entry
    WHERE space = $1 AND (id, author) IN (SELECT * FROM unnest($2::bytea[], $3::bytea[])))";

/// Whether a fact a step makes is under an id that already names a fact of the space.
const MADE: &str =
    "SELECT EXISTS (SELECT 1 FROM {s}.fact WHERE space = $1 AND id = ANY($2::bytea[]))";

/// Commits a step if its numbers are below 2^63, its era is the store's, the space's head the one
/// it expects and each signal it rests on unchanged. A step that
/// serves, that carries work under a hold or a turn, that rests on a signal's value by its bytes, or whose fact counts in a measure is refused as not built, and writes nothing: this
/// store keeps none of them yet. So is a step that holds one act's several entries under one
/// author and id, which this store keeps once each.
pub(crate) async fn commit(store: &Postgres, step: &Step) -> Result<Commit, Error> {
    committed(store, step, BEGIN, || ()).await
}

/// Commits a step as [`commit`] does, its first flight opened by `opening`, and runs `point`, a
/// point of the crate's tests, once that flight is answered and before the checks: where the kill
/// harness's pair holds its child, the head moved inside the transaction `opening` began, and
/// nothing else written. A commit answers only once `COMMIT` has returned.
pub(crate) async fn committed(
    store: &Postgres,
    step: &Step,
    opening: &'static str,
    point: impl FnOnce(),
) -> Result<Commit, Error> {
    bounded(step)?;
    let counts = step.facts.iter().any(|fact| !fact.keys.counts.is_empty());
    let carried = step.worked.is_some() || !step.heads.is_empty() || !step.turns.is_empty();
    let carried = carried || !step.values.is_empty();
    if carried || counts || form::twice(&step.entries) {
        return Err(Error::NotBuilt);
    }
    let regions = form::regions(step)?;
    let client = store.client().await?;
    let mut open = Open::on(&client);
    let looked = looked(store, &client, step, opening).await;
    point();
    let decided = match looked {
        Ok(looked) => decided(step, &looked),
        Err(error) => Err(error),
    };
    match decided {
        Ok(Decided::Lands(last)) => {
            let answered = written::written(store, &client, step, last, &regions).await;
            open.ended();
            answered.map(|()| Commit::Landed(last.at))
        }
        Ok(Decided::Moved(moved)) => {
            rolled_back(&client, &mut open).await?;
            Ok(Commit::Moved(moved))
        }
        Err(error) => {
            rolled_back(&client, &mut open).await?;
            Err(error)
        }
    }
}

/// Ends the commit's transaction with nothing written.
///
/// # Errors
///
/// [`Error::Unavailable`] when the server does not answer, so that a transaction never stays open
/// unseen on a connection a call gave back.
pub(crate) async fn rolled_back(client: &Client, open: &mut Open<'_>) -> Result<(), Error> {
    let answered = client.batch_execute("ROLLBACK").await;
    open.ended();
    answered.map_err(fault)
}

/// Holds what the first flight read: the era, the head as it stands, whether the head moved from
/// the one the step expects, the time of the entry the step follows, each signal's last time,
/// whether an id is recorded, and whether a fact the step makes is held already.
struct Looked {
    /// The store's era, read after the head's move.
    era: Era,
    /// The space's head as it stands after the move.
    now: Head,
    /// Whether the head was moved from the one the step expects; none for a step of no entry,
    /// which moves nothing.
    moved_from: Option<bool>,
    /// The time of the entry at the expected revision, none for the empty head.
    followed: Option<Time>,
    /// The time of each signal's last value, by its kept signal and what it names.
    signals: BTreeMap<(Vec<u8>, Vec<u8>), i64>,
    /// Whether an author already holds an id of the step.
    recorded: bool,
    /// Whether a fact the step makes is under an id that already names a fact of the space.
    made_twice: bool,
}

/// Holds the keys of a step's first flight as the statements take them.
struct Named {
    /// The space.
    space: Vec<u8>,
    /// The head the step lands at: its last entry's generation, revision and time.
    landing: Option<(i64, i64, i64)>,
    /// The head it expects: its generation and revision.
    expected: (i64, i64),
    /// Each guard's signal, in its kept form.
    signals: Vec<Vec<u8>>,
    /// What each guard's signal names.
    abouts: Vec<Vec<u8>>,
    /// Each entry's id.
    ids: Vec<Vec<u8>>,
    /// Each entry's author, in its kept form.
    authors: Vec<Vec<u8>>,
    /// The id of each fact the step makes.
    made: Vec<Vec<u8>>,
}

impl Named {
    /// Returns the keys of a step.
    fn of(step: &Step) -> Result<Self, Error> {
        let landing = step
            .entries
            .last()
            .map(|last| {
                Ok::<_, Error>((
                    number(last.at.generation.0)?,
                    number(last.at.revision.0)?,
                    number(last.time.0)?,
                ))
            })
            .transpose()?;
        Ok(Self {
            space: keys::space(&step.space).as_bytes().to_vec(),
            landing,
            expected: (
                number(step.expected.generation.0)?,
                number(step.expected.revision.0)?,
            ),
            signals: step
                .signals
                .iter()
                .map(|guard| keys::signal(guard.signal).as_bytes().to_vec())
                .collect(),
            abouts: step
                .signals
                .iter()
                .map(|guard| guard.about.0.as_bytes().to_vec())
                .collect(),
            ids: step
                .entries
                .iter()
                .map(|entry| entry.id.0.as_bytes().to_vec())
                .collect(),
            authors: step
                .entries
                .iter()
                .map(|entry| keys::author(&entry.author).into_bytes())
                .collect(),
            made: step
                .facts
                .iter()
                .filter(|fact| fact.made)
                .map(|fact| fact.id.0.as_bytes().to_vec())
                .collect(),
        })
    }
}

/// Opens the transaction by `opening` and reads, in one flight: the head moved where the step has
/// an entry, then the era and the head, the step's signals, whether its ids are recorded and
/// whether a fact it makes is held already.
async fn looked(
    store: &Postgres,
    client: &Client,
    step: &Step,
    opening: &'static str,
) -> Result<Looked, Error> {
    let named = Named::of(step)?;
    let (first, moving, look) = (store.sql(FIRST), store.sql(MOVE), store.sql(LOOK));
    let (guards, ids, made) = (store.sql(GUARDS), store.sql(IDS), store.sql(MADE));
    let (generation, revision, time) = named.landing.unwrap_or_default();
    let (expected_generation, expected_revision) = named.expected;
    let from_empty: [(&(dyn ToSql + Sync), Type); 4] = [
        (&named.space, Type::BYTEA),
        (&generation, Type::INT8),
        (&revision, Type::INT8),
        (&time, Type::INT8),
    ];
    let from_expected: [(&(dyn ToSql + Sync), Type); 6] = [
        (&named.space, Type::BYTEA),
        (&generation, Type::INT8),
        (&revision, Type::INT8),
        (&time, Type::INT8),
        (&expected_generation, Type::INT8),
        (&expected_revision, Type::INT8),
    ];
    let at_expected: [(&(dyn ToSql + Sync), Type); 2] = [
        (&named.space, Type::BYTEA),
        (&expected_revision, Type::INT8),
    ];
    let by_guards: [(&(dyn ToSql + Sync), Type); 3] = [
        (&named.space, Type::BYTEA),
        (&named.signals, Type::BYTEA_ARRAY),
        (&named.abouts, Type::BYTEA_ARRAY),
    ];
    let by_ids: [(&(dyn ToSql + Sync), Type); 3] = [
        (&named.space, Type::BYTEA),
        (&named.ids, Type::BYTEA_ARRAY),
        (&named.authors, Type::BYTEA_ARRAY),
    ];
    let by_made: [(&(dyn ToSql + Sync), Type); 2] = [
        (&named.space, Type::BYTEA),
        (&named.made, Type::BYTEA_ARRAY),
    ];
    let lands = named.landing.is_some();
    let mut flight = vec![fixed(client, opening)];
    if lands {
        flight.push(if step.expected == EMPTY {
            typed(client, &first, &from_empty)
        } else {
            typed(client, &moving, &from_expected)
        });
    }
    flight.push(typed(client, &look, &at_expected));
    flight.push(typed(client, &guards, &by_guards));
    if lands {
        flight.push(typed(client, &ids, &by_ids));
    }
    // A step that makes no fact reads nothing of the table of facts, as one that moves none writes
    // nothing to it.
    if lands && !named.made.is_empty() {
        flight.push(typed(client, &made, &by_made));
    }
    let mut answers = all(flight)
        .await
        .into_iter()
        .collect::<Result<Vec<_>, _>>()
        .map_err(fault)?
        .into_iter()
        .skip(1);
    let moved_from = if lands {
        Some(!answers.next().unwrap_or_default().is_empty())
    } else {
        None
    };
    let look = answers.next().unwrap_or_default();
    let signals = answers.next().unwrap_or_default();
    let recorded = answers.next().unwrap_or_default();
    let twice = answers.next().unwrap_or_default();
    read(&look, &signals, (&recorded, &twice), moved_from)
}

/// Returns what the first flight's answers say: the era, the head and the time it follows, each
/// signal's last time, whether an id is recorded, and whether a fact made is held already.
fn read(
    look: &[Row],
    signals: &[Row],
    (recorded, twice): (&[Row], &[Row]),
    moved_from: Option<bool>,
) -> Result<Looked, Error> {
    let Some(look) = look.first() else {
        return Err(Error::Unreadable);
    };
    let era = Era(natural(column(look, 0)?)?);
    let generation: Option<i64> = column(look, 1)?;
    let revision: Option<i64> = column(look, 2)?;
    let time: Option<i64> = column(look, 3)?;
    let kept = generation
        .zip(revision)
        .zip(time)
        .map(|((generation, revision), time)| (generation, revision, time));
    let followed: Option<i64> = column(look, 4)?;
    let mut last = BTreeMap::new();
    for row in signals {
        last.insert((column(row, 0)?, column(row, 1)?), column(row, 2)?);
    }
    let recorded = match recorded.first() {
        Some(row) => column(row, 0)?,
        None => false,
    };
    let made_twice = match twice.first() {
        Some(row) => column(row, 0)?,
        None => false,
    };
    Ok(Looked {
        era,
        now: standing(kept)?,
        moved_from,
        followed: followed.map(natural).transpose()?.map(Time),
        signals: last,
        recorded,
        made_twice,
    })
}

/// Names what the checks decided: the step lands at its last entry, or something it rests on
/// moved.
enum Decided<'a> {
    /// The step lands; its last entry.
    Lands(&'a Recorded),
    /// What moved.
    Moved(Moved),
}

/// Checks in the port's order what the first flight read: the era, the head, each signal, then
/// the step's form, its ids and the facts it makes.
fn decided<'a>(step: &'a Step, looked: &Looked) -> Result<Decided<'a>, Error> {
    if looked.era != step.era {
        return Err(Error::StaleEra);
    }
    let held = looked.moved_from.unwrap_or(looked.now.at == step.expected);
    if !held {
        return Ok(Decided::Moved(Moved::Head { now: looked.now.at }));
    }
    let changed: Vec<(Signal, Id)> = step
        .signals
        .iter()
        .filter(|guard| {
            let key = (
                keys::signal(guard.signal).as_bytes().to_vec(),
                guard.about.0.as_bytes().to_vec(),
            );
            looked.signals.get(&key).copied() != i64::try_from(guard.at.0).ok()
        })
        .map(|guard| (guard.signal, guard.about.clone()))
        .collect();
    if !changed.is_empty() {
        return Ok(Decided::Moved(Moved::Signal { changed }));
    }
    let expected = Head {
        at: step.expected,
        time: looked.followed,
    };
    let last = form::checked(step, &expected)?;
    if looked.recorded {
        return Err(Error::IdRecorded);
    }
    if looked.made_twice {
        return Err(Error::MadeTwice);
    }
    Ok(Decided::Lands(last))
}
