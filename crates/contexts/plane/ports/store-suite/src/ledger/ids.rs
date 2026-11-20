// SPDX-License-Identifier: Apache-2.0
//! The clauses of what never goes back or changes: the store's time, an entry's time and its
//! pair of generation and revision, an author's id, and an entry once written.

use kernel::shape::ledger::{Bookmark, Space};
use kernel::shape::parties::Author;
use store::{By, Era, Error, Ledger, Step};

use super::Clause;
use crate::calls::{entries_read_back, head, opened, read, steps, unwritten};
use crate::factory::{again, answered};
use crate::fixture::{EMPTY, at, author, entry, head_after, id, next, step};
use crate::{Broken, Factory, Faults, Point, Ran, judge};

/// Returns a step of one entry, at `at`, on the head `on`.
fn single(
    s: &Space,
    era: Era,
    on: Bookmark,
    at: Bookmark,
    time: u64,
    who: &Author,
    name: &str,
) -> Step {
    step(
        s,
        era,
        on,
        vec![entry(at, time, who, name, name.as_bytes())],
        Vec::new(),
    )
}

/// Holds that the store's time never runs back, and neither does an entry's time or its pair of
/// generation and revision (§1.1; P8, §11).
///
/// The store's time is read twice on one handle and once more on another, and none is before
/// the one read before it. An entry at the time of the one before lands; one before it is
/// refused, alone or after another in its own step. An entry at an earlier generation is
/// refused as not next; one at a later generation and a later revision lands, after which the
/// earlier generation is refused too. The store does not hold an entry's time against its own:
/// that is the plane's, which stamps the time.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn time_and_pairs_never_run_back<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::TimeAndPairsNeverRunBack;
    clause.judged(
        async {
            let (place, store, s, era) = opened(factory).await?;
            let other = again(factory, &place).await?;
            let first = answered("time", store.time().await)?;
            let second = answered("time", store.time().await)?;
            judge::never_back(first, second)?;
            judge::never_back(second, answered("time", other.time().await)?)?;
            let p = author("p");
            let commit =
                |on, place, time, name| store.commit(single(&s, era, on, place, time, &p, name));
            judge::landed(&commit(EMPTY, at(1, 1), 10, "a").await, at(1, 1))?;
            judge::landed(&commit(at(1, 1), at(1, 2), 10, "b").await, at(1, 2))?;
            judge::refused(&commit(at(1, 2), at(1, 3), 9, "c").await, Error::TimeBehind)?;
            let behind_within = step(
                &s,
                era,
                at(1, 2),
                vec![
                    entry(at(1, 3), 11, &p, "c", b"c"),
                    entry(at(1, 4), 10, &p, "d", b"d"),
                ],
                Vec::new(),
            );
            judge::refused(&store.commit(behind_within).await, Error::TimeBehind)?;
            judge::refused(&commit(at(1, 2), at(0, 3), 11, "c").await, Error::NotNext)?;
            judge::landed(&commit(at(1, 2), at(1, 3), 11, "c").await, at(1, 3))?;
            judge::landed(&commit(at(1, 3), at(2, 10), 11, "e").await, at(2, 10))?;
            judge::refused(&commit(at(2, 10), at(1, 11), 12, "f").await, Error::NotNext)?;
            judge::refused(&commit(at(2, 10), at(2, 10), 12, "f").await, Error::NotNext)?;
            judge::head(&head(&store, &s).await?, at(2, 10))?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that an author holds an id once, another author may hold it too, and a writer whose
/// commit went unanswered finds by the id what was recorded (§9, clause 3; P7, §11).
///
/// An id held by one author lands for another, and is refused for the first, across steps and
/// twice in one step; a read by the id finds each author's entry. Behind [`Faults`], a commit
/// faulted before it reaches the store lands when it is made again; one faulted after it and
/// before its answer is told the head moved when it is made again, and its entry is found by
/// its id, once.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn an_id_is_held_once_per_author<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AnIdIsHeldOncePerAuthor;
    clause.judged(
        async {
            let (_place, handle, s, era) = opened(factory).await?;
            let store = Faults::new(handle);
            let (first, second, third) = (author("p"), author("q"), author("r"));
            let one = |on, who: &Author, name, written: &[u8]| {
                step(
                    &s,
                    era,
                    on,
                    vec![entry(next(on), 1, who, name, written)],
                    Vec::new(),
                )
            };
            judge::landed(
                &store.commit(one(EMPTY, &first, "x", b"first")).await,
                at(1, 1),
            )?;
            judge::landed(
                &store.commit(one(at(1, 1), &second, "x", b"other")).await,
                at(1, 2),
            )?;
            judge::refused(
                &store.commit(one(at(1, 2), &first, "x", b"again")).await,
                Error::IdRecorded,
            )?;
            let twice = step(
                &s,
                era,
                at(1, 2),
                vec![
                    entry(at(1, 3), 1, &third, "y", b"1"),
                    entry(at(1, 4), 1, &third, "y", b"2"),
                ],
                Vec::new(),
            );
            judge::refused(&store.commit(twice).await, Error::IdRecorded)?;
            let x = read(&store, &s, By::Entry(id("x"))).await?;
            judge::rows(&x, &[("x", b"first"), ("x", b"other")])?;
            unwritten(&store, &s, &["y"]).await?;
            store.arm(Point::BeforeTheCommit);
            judge::refused(
                &store.commit(one(at(1, 2), &first, "z", b"z")).await,
                Error::Unavailable,
            )?;
            unwritten(&store, &s, &["z"]).await?;
            judge::landed(
                &store.commit(one(at(1, 2), &first, "z", b"z")).await,
                at(1, 3),
            )?;
            store.arm(Point::BeforeTheAnswer);
            judge::refused(
                &store.commit(one(at(1, 3), &first, "w", b"w")).await,
                Error::Unavailable,
            )?;
            judge::moved_head(
                &store.commit(one(at(1, 3), &first, "w", b"w")).await,
                at(1, 4),
            )?;
            judge::rows(&read(&store, &s, By::Entry(id("w"))).await?, &[("w", b"w")])?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that an entry never changes, whatever is committed after it (§1.1).
///
/// Three workload steps are read back by their entries' ids, as written; three more steps move
/// the same facts, and a step that names an id of the first again is refused; every entry of the
/// first three reads back as written still.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn an_entry_never_changes<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AnEntryNeverChanges;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            steps(&store, &s, era, 1, 3).await?;
            entries_read_back(&store, &s, era, 1, 3).await?;
            steps(&store, &s, era, 4, 6).await?;
            let now = head_after(6);
            let again = single(&s, era, now, next(now), 6, &author("a1"), "s1e0");
            judge::refused(&store.commit(again).await, Error::IdRecorded)?;
            entries_read_back(&store, &s, era, 1, 3).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}
