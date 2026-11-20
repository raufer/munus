// SPDX-License-Identifier: Apache-2.0
//! The clauses of work at once: writers that race on one head, writers that retry until each of
//! their steps lands, and readers beside a writer.
//!
//! Each writer and each reader has a handle of its own on one place, and runs through
//! [`Factory::apart`], so that they run at once and not one after the other. A loop of reads
//! gives way between reads, so that it holds no runtime of one thread for itself.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use kernel::shape::ledger::{Bookmark, Space};
use kernel::shape::parties::Party;
use store::{By, Capability, Commit, Era, Keys, Ledger, Moved, Step, Store};

use super::Clause;
use crate::calls::{head, opened, read, steps};
use crate::factory::{again, answered, fresh, give_way};
use crate::fixture::{EMPTY, at, author, entry, fact, id, next, party, seat, space, step};
use crate::{Broken, Factory, Ran, judge};

/// How many readers run beside a writer.
const READERS: usize = 2;

/// How many steps each writer that retries commits.
const EACH: u64 = 40;

/// How many facts each step of the wide workload moves.
const WIDE: usize = 50;

/// Returns `count` handles on one new place, with the space `a` and the store's era; or none,
/// where the store lacks several writers at once.
async fn several<F: Factory>(
    factory: &F,
    count: usize,
) -> Result<Option<(F::Place, Vec<F::Opened>, Space, Era)>, String>
where
    F::Opened: Ledger,
{
    let (place, first) = fresh(factory).await?;
    if first.lacks().contains(&Capability::SeveralWriters) {
        return Ok(None);
    }
    let home = space("a");
    let era = head(&first, &home).await?.era;
    let mut handles = vec![first];
    while handles.len() < count {
        handles.push(again(factory, &place).await?);
    }
    Ok(Some((place, handles, home, era)))
}

/// Names what a reader beside a writer reads and judges.
#[derive(Clone, Copy)]
enum Watch {
    /// The workload's facts, and the first entry of the step after them.
    Steps,
    /// The wide workload's facts.
    Wide,
}

/// Runs a writer and readers at once, each reader on a handle of its own and until the writer
/// has stopped, judging each read; and holds that each reader's last read saw step `last`.
async fn beside_a_writer<F: Factory>(
    factory: &F,
    place: &F::Place,
    s: &Space,
    writing: impl Future<Output = Result<(), String>> + Send + 'static,
    (watch, last): (Watch, u64),
) -> Result<(), String>
where
    F::Opened: Ledger,
{
    let mut handles = Vec::new();
    while handles.len() < READERS {
        handles.push(again(factory, place).await?);
    }
    let stopped = Arc::new(AtomicBool::new(false));
    let reading: Vec<_> = handles
        .into_iter()
        .map(|handle| factory.apart(reads(handle, s.clone(), Arc::clone(&stopped), watch)))
        .collect();
    let stop = Arc::clone(&stopped);
    let wrote = factory.apart(async move {
        // The readers stop once the writer has, however it ended.
        let wrote = writing.await;
        stop.store(true, Ordering::SeqCst);
        wrote
    });
    wrote.await?;
    for read in reading {
        judge::equal("the last step a reader saw", &read.await?, &last)?;
    }
    Ok(())
}

/// Reads what `watch` names until the writer has stopped, judging each read, and returns the
/// step its last read saw.
async fn reads<L: Ledger>(
    reader: L,
    s: Space,
    stopped: Arc<AtomicBool>,
    watch: Watch,
) -> Result<u64, String> {
    loop {
        let last = stopped.load(Ordering::SeqCst);
        let k = match watch {
            Watch::Steps => {
                let k = judge::step_whole(&read(&reader, &s, By::Party(party())).await?)?;
                let first = read(&reader, &s, By::Entry(id(&format!("s{}e0", k + 1)))).await?;
                judge::entry_seen_whole(&first, k + 1)?;
                k
            }
            Watch::Wide => {
                judge::one_revision(&read(&reader, &s, By::Party(wide_party())).await?, WIDE)?
            }
        };
        if last {
            return Ok(k);
        }
        give_way().await;
    }
}

/// Holds that of writers that race on one head exactly one lands, and each other is told where
/// the head moved (§9, clause 2).
///
/// Four handles on one store each read the head, then each commits a step on it, all at once;
/// in each of thirty rounds one lands at the next revision and three are told the head moved
/// there. It is not run on a store that lacks several writers at once.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn racing_connections_one_lands<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    const ROUNDS: u64 = 30;
    let clause = Clause::RacingConnectionsOneLands;
    clause.judged(
        async {
            let Some((_place, handles, s, era)) = several(factory, 4).await? else {
                return Ok(Ran::Lacked(Capability::SeveralWriters));
            };
            let racers: Vec<_> = handles.into_iter().map(Arc::new).collect();
            let mut now = EMPTY;
            for round in 1..=ROUNDS {
                for racer in &racers {
                    judge::head(&head(racer.as_ref(), &s).await?, now)?;
                }
                let started: Vec<_> = racers
                    .iter()
                    .enumerate()
                    .map(|(n, racer)| {
                        let (racer, name) = (Arc::clone(racer), format!("r{round}-{n}"));
                        let racing = one(&s, era, now, round, &name);
                        factory.apart(async move { racer.commit(racing).await })
                    })
                    .collect();
                let mut answers = Vec::new();
                for answer in started {
                    answers.push(answer.await);
                }
                now = judge::one_landed(&answers, now)?;
            }
            for racer in &racers {
                judge::head(&head(racer.as_ref(), &s).await?, at(1, ROUNDS))?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that writers that retry on a moved head land each step once, at contiguous revisions
/// (§9, clause 2).
///
/// Four writers, each with a handle of its own, commit forty steps of one entry each, all at
/// once, reading the head again whenever they are told it moved. Every step lands once, the head
/// ends at the revision of the hundred and sixtieth, and each entry reads back by its id. It is
/// not run on a store that lacks several writers at once.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn retrying_writers_are_serialised<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    const WRITERS: usize = 4;
    let clause = Clause::RetryingWritersAreSerialised;
    clause.judged(
        async {
            let Some((place, writers, s, era)) = several(factory, WRITERS).await? else {
                return Ok(Ran::Lacked(Capability::SeveralWriters));
            };
            let started: Vec<_> = writers
                .into_iter()
                .enumerate()
                .map(|(w, writer)| factory.apart(write_each(writer, s.clone(), era, w)))
                .collect();
            for writing in started {
                writing.await?;
            }
            let reader = again(factory, &place).await?;
            let all = (0..WRITERS).map(|_| EACH).sum();
            judge::head(&head(&reader, &s).await?, at(1, all))?;
            for w in 0..WRITERS {
                for n in 0..EACH {
                    let name = format!("w{w}-{n}");
                    let found = read(&reader, &s, By::Entry(id(&name))).await?;
                    judge::rows(&found, &[(&name, name.as_bytes())])?;
                }
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Commits a writer's steps, each read again on its head until it lands, and returns how many
/// times it was told the head moved.
async fn write_each<L: Ledger>(writer: L, s: Space, era: Era, w: usize) -> Result<u64, String> {
    const RETRIES: u64 = 100_000;
    let mut retries = 0_u64;
    for n in 0..EACH {
        let name = format!("w{w}-{n}");
        loop {
            let now = head(&writer, &s).await?.head;
            let answer = answered("commit", writer.commit(one(&s, era, now, 1, &name)).await)?;
            match answer {
                Commit::Landed(landed) if landed == next(now) => break,
                Commit::Moved(Moved::Head { .. }) if retries < RETRIES => retries += 1,
                Commit::Landed(_) | Commit::Moved(Moved::Head { .. } | Moved::Signal { .. }) => {
                    return Err(format!(
                        "a writer that retried {retries} times was answered {} on the head at {}",
                        judge::described(&Ok(answer)),
                        judge::shown(now)
                    ));
                }
            }
            give_way().await;
        }
    }
    Ok(retries)
}

/// Returns a step of one entry on a head, whose bytes are its id.
fn one(s: &Space, era: Era, now: Bookmark, time: u64, name: &str) -> Step {
    let written = entry(next(now), time, &author("p"), name, name.as_bytes());
    step(s, era, now, vec![written], Vec::new())
}

/// Holds that no reader sees part of a step: its facts and its entries appear with the head at
/// its end (§9, clause 2).
///
/// One writer commits two hundred workload steps while two readers, each with a handle of its
/// own, read the workload's facts by party and the first entry of the next step by its id, again
/// and again: every read sees whole steps alone, and each reader's last read, made after the
/// writer ended, sees the last step.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn no_reader_sees_part_of_a_step<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    const STEPS: u64 = 200;
    let clause = Clause::NoReaderSeesPartOfAStep;
    clause.judged(
        async {
            let (place, writer, s, era) = opened(factory).await?;
            let written = s.clone();
            let writing = async move { steps(&writer, &written, era, 1, STEPS).await.map(drop) };
            beside_a_writer(factory, &place, &s, writing, (Watch::Steps, STEPS)).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Returns the party the wide workload's facts name.
fn wide_party() -> Party {
    Party::Seat(seat("wide"))
}

/// Returns step `k` of the wide workload: one entry, and every one of its facts moved to `k`.
fn wide(s: &Space, era: Era, k: u64) -> Step {
    let before = if k == 1 { EMPTY } else { at(1, k - 1) };
    let written = k.to_string();
    let facts = (0..WIDE)
        .map(|f| {
            let keys = Keys {
                parties: vec![wide_party()],
                ..Keys::default()
            };
            fact(&format!("f{f}"), written.as_bytes(), keys)
        })
        .collect();
    let name = format!("wide{k}");
    let written = entry(next(before), k, &author("p"), &name, name.as_bytes());
    step(s, era, before, vec![written], facts)
}

/// Holds that every read is at one revision: all it finds is of the head it gives.
///
/// One writer commits a hundred steps, each moving fifty facts of one party to its number,
/// while two readers, each with a handle of its own, read the fifty by party again and again:
/// every read finds the fifty at one number and gives the head of that step, and each reader's
/// last read, made after the writer ended, sees the last step.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_reader_sees_one_revision_throughout<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    const STEPS: u64 = 100;
    let clause = Clause::AReaderSeesOneRevisionThroughout;
    clause.judged(
        async {
            let (place, writer, s, era) = opened(factory).await?;
            let written = s.clone();
            let writing = async move {
                for k in 1..=STEPS {
                    judge::landed(&writer.commit(wide(&written, era, k)).await, at(1, k))?;
                }
                Ok(())
            };
            beside_a_writer(factory, &place, &s, writing, (Watch::Wide, STEPS)).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}
