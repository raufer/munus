// SPDX-License-Identifier: Apache-2.0
//! The clauses of the order a ledger keeps: one ledger for each space, revisions contiguous
//! from one, a step whole or not at all, the head and the era a commit rests on, and the order
//! in which a commit checks them.

use store::{By, Era, Error, Ledger};

use super::Clause;
use crate::calls::{entries_read_back, head, opened, read, steps, unwritten};
use crate::fixture::{
    EMPTY, at, author, entry, head_after, id, ids, next, party, space, step, workload,
};
use crate::{Broken, Factory, Ran, judge};

/// Holds that each space has one ledger, and nothing is ordered across two (§1.1; §9,
/// clause 1).
///
/// A step on one space lands on the head read before another space's step landed, each space
/// counts its own revisions, and its facts and ids are its own: the same author's id lands in
/// two spaces. The installation's ledger is a space to a store, so any two spaces hold it.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn spaces_are_ordered_apart<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::SpacesAreOrderedApart;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let b = space("b");
            steps(&store, &a, era, 1, 1).await?;
            judge::head(&head(&store, &b).await?, EMPTY)?;
            steps(&store, &a, era, 2, 2).await?;
            judge::landed(&store.commit(workload(&b, era, 1)).await, head_after(1))?;
            judge::head(&head(&store, &a).await?, head_after(2))?;
            judge::head(&head(&store, &b).await?, head_after(1))?;
            let steps_of = |of| read(&store, of, By::Party(party()));
            judge::rows(&steps_of(&a).await?, &[("steps", b"2"), ("size", b"3")])?;
            judge::rows(&steps_of(&b).await?, &[("steps", b"1"), ("size", b"2")])?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that each entry takes the next revision, from 1, and that an entry that leaves a gap or
/// repeats a revision is refused (§1.1).
///
/// Forty steps of one to four entries land at contiguous revisions, each read back by its id;
/// an entry two past the head, one at the head, and two of one step at one revision are each
/// refused as not next, and leave nothing.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn revisions_are_contiguous_from_one<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    const STEPS: u64 = 40;
    let clause = Clause::RevisionsAreContiguousFromOne;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let last = steps(&store, &s, era, 1, STEPS).await?;
            judge::head(&head(&store, &s).await?, last)?;
            let p = author("p");
            let refused = [
                vec![entry(at(1, last.revision.0 + 2), STEPS, &p, "gap", b"gap")],
                vec![entry(last, STEPS, &p, "repeat", b"repeat")],
                vec![
                    entry(next(last), STEPS, &p, "one", b"one"),
                    entry(next(last), STEPS, &p, "two", b"two"),
                ],
            ];
            for entries in refused {
                let answer = store.commit(step(&s, era, last, entries, Vec::new())).await;
                judge::refused(&answer, Error::NotNext)?;
            }
            judge::head(&head(&store, &s).await?, last)?;
            unwritten(&store, &s, &["gap", "repeat", "one", "two"]).await?;
            entries_read_back(&store, &s, era, 1, STEPS).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a step lands whole or not at all: a refused step writes none of its entries or
/// facts and takes no revision (§9, clauses 2 and 9).
///
/// The steps carry what they add to a measure and the seat whose head they advance, which no
/// call reads back; they are held by what can be read. A step whose last entry repeats an id of
/// its author is refused, its other entries and its facts are not written, and the same step
/// with a new id then lands at the revisions it named; a step with no entry is refused.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_step_lands_whole_or_not_at_all<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AStepLandsWholeOrNotAtAll;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            steps(&store, &s, era, 1, 1).await?;
            let mut failing = workload(&s, era, 2);
            if let Some(last) = failing.entries.last_mut() {
                last.id = id("s1e0");
                last.author = author("a1");
            }
            judge::refused(&store.commit(failing).await, Error::IdRecorded)?;
            let facts = read(&store, &s, By::Party(party())).await?;
            judge::rows(&facts, &[("steps", b"1"), ("size", b"2")])?;
            judge::head(&facts, head_after(1))?;
            unwritten(&store, &s, &ids(2)).await?;
            steps(&store, &s, era, 2, 2).await?;
            let empty = step(
                &s,
                era,
                head_after(2),
                Vec::new(),
                workload(&s, era, 3).facts,
            );
            judge::refused(&store.commit(empty).await, Error::EmptyStep)?;
            let facts = read(&store, &s, By::Party(party())).await?;
            judge::rows(&facts, &[("steps", b"2"), ("size", b"3")])?;
            judge::head(&facts, head_after(2))?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a commit lands only on the head it expects, and gives the head as it is now where
/// it moved.
///
/// After one step, a step on the empty head, one on the head of another generation and one on a
/// revision behind are each told the head moved, with the head as it is, and write nothing; the
/// step on the head as it is then lands.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_commit_on_a_moved_head_is_refused<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::ACommitOnAMovedHeadIsRefused;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let now = steps(&store, &s, era, 1, 1).await?;
            let behind = at(1, now.revision.0 - 1);
            for expected in [EMPTY, at(2, now.revision.0), behind] {
                let mut stale = workload(&s, era, 2);
                stale.expected = expected;
                judge::moved_head(&store.commit(stale).await, now)?;
            }
            unwritten(&store, &s, &ids(2)).await?;
            judge::head(&head(&store, &s).await?, now)?;
            steps(&store, &s, era, 2, 2).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a step of an era that is not the store's is refused, and writes nothing.
///
/// The era is the one a read gives; a step of the era after it, and of the one before where
/// there is one, is refused as of a stale era; the same step of the store's era lands.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_step_of_another_era_is_refused<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AStepOfAnotherEraIsRefused;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let others = [era.0.checked_add(1), era.0.checked_sub(1)];
            for other in others.into_iter().flatten() {
                let answer = store.commit(workload(&s, Era(other), 1)).await;
                judge::refused(&answer, Error::StaleEra)?;
            }
            unwritten(&store, &s, &ids(1)).await?;
            judge::head(&head(&store, &s).await?, EMPTY)?;
            steps(&store, &s, era, 1, 1).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a commit checks the era, then the head, then the step: no entry, an entry out of
/// order, a time behind, an id recorded.
///
/// Each step breaks two of these at once, and the answer is the one checked first: a stale era
/// on a moved head; a moved head with no entry; a gap with a time behind; a time behind with an
/// id recorded; and last an id recorded alone, after a step with no entry alone. Nothing is
/// written by any.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_commit_checks_in_the_port_s_order<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::TheCommitChecksInThePortSOrder;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let p = author("p");
            let first = step(
                &s,
                era,
                EMPTY,
                vec![entry(at(1, 1), 5, &p, "x", b"x")],
                Vec::new(),
            );
            let now = at(1, 1);
            judge::landed(&store.commit(first).await, now)?;
            let stale = Era(era.0.wrapping_add(1));
            let y = entry(at(1, 2), 5, &p, "y", b"y");
            let stale_and_moved = step(&s, stale, EMPTY, vec![y], Vec::new());
            judge::refused(&store.commit(stale_and_moved).await, Error::StaleEra)?;
            let moved_and_empty = step(&s, era, EMPTY, Vec::new(), Vec::new());
            judge::moved_head(&store.commit(moved_and_empty).await, now)?;
            let empty = step(&s, era, now, Vec::new(), Vec::new());
            judge::refused(&store.commit(empty).await, Error::EmptyStep)?;
            let ordered = [
                (entry(at(1, 3), 1, &p, "y", b"y"), Error::NotNext),
                (entry(at(1, 2), 1, &p, "x", b"x"), Error::TimeBehind),
                (entry(at(1, 2), 5, &p, "x", b"x"), Error::IdRecorded),
            ];
            for (breaking, error) in ordered {
                let answer = store
                    .commit(step(&s, era, now, vec![breaking], Vec::new()))
                    .await;
                judge::refused(&answer, error)?;
            }
            unwritten(&store, &s, &["y"]).await?;
            judge::head(&head(&store, &s).await?, now)?;
            Ok(Ran::Held)
        }
        .await,
    )
}
