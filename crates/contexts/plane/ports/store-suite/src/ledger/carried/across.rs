// SPDX-License-Identifier: Apache-2.0
//! The clauses of what steps carried across the operator's calls: an export and an import, and a
//! backup and a restore.

use kernel::shape::ledger::{Bookmark, Space, Time};
use kernel::shape::seats::Seat;
use kernel::shape::turn::Item;
use store::{Begun, Capability, Era, Keys, Ledger, Operator, SeatHead, Work};

use super::{Clause, counted, given, one, seat_in, served, work, worked_at};
use crate::calls::{commit, opened};
use crate::fixture::{EMPTY, at, author, entry, fact, step};
use crate::operator::bytes::{Kept, ODD};
use crate::operator::{after, backed, backup, export, import, restore};
use crate::{Broken, Factory, Ran, judge};

/// What a store gives back of what steps carried at the seat `s1`, the hold `h` and the region of
/// the seat `s`.
type Carried = (SeatHead, Work, Begun);

/// Commits the step that follows `on` in the space `a`: it serves `word` with `fact` to `s1`,
/// carries work under `h` at `time`, and keys the fact `hold` at the seat `s`.
async fn carrying<L: Ledger>(
    store: &L,
    (a, era, on): (&Space, Era, Bookmark),
    (word, fact_id): (Item, &str),
    time: u64,
    hold: &str,
) -> Result<Bookmark, String> {
    let next = at(1, on.revision.0 + 1);
    let name = format!("at{}", next.revision.0);
    let keys = Keys {
        regions: vec![one(&seat_in(a, "s"))],
        ..Keys::default()
    };
    let made = vec![entry(next, time, &author("p"), &name, name.as_bytes())];
    let mut one_step = step(a, era, on, made, vec![fact(hold, hold.as_bytes(), keys)]);
    one_step.heads = vec![served(&seat_in(a, "s1"), word, fact_id)];
    one_step.worked = Some(work("h", time, None));
    judge::landed(&commit(store, one_step).await, next)?;
    Ok(next)
}

/// Returns what the store gives back of what steps carried in the space `a`.
async fn carried<L: Ledger>(store: &L, a: &Space) -> Result<Carried, String> {
    let s1: Seat = seat_in(a, "s1");
    Ok((
        given(store, a, &s1).await?,
        worked_at(store, a, "h").await?,
        counted(store, a, &one(&seat_in(a, "s"))).await?,
    ))
}

/// Returns what was read of what steps carried, as it reads at another era.
fn at_era((served_to, worked, begun): &Carried, era: Era) -> Carried {
    (
        SeatHead {
            era,
            ..served_to.clone()
        },
        Work { era, ..*worked },
        Begun { era, ..*begun },
    )
}

/// Holds that what steps served, the work under each hold and the holds begun at each region read
/// back alike after an export and an import, at the era the import began.
///
/// Two steps of the space `a` each serve an item to `s1`, carry work under `h` and key a hold at
/// the seat `s`: the first `h1`, the second `h2`. The export, imported into a new place at the era
/// after that place's, cut otherwise than it was written, gives back at that era what the store
/// exported from read: the two items served to `s1` in their order, the second work under `h`, and
/// 2 holds begun at `s`, each at the head of the second step. A step that follows there, which serves
/// a third item, is work at 5 and keys a third hold, reads back after them: three items in their
/// order, the work at 5 and 3 holds begun.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn an_export_and_an_import_keep_what_steps_carried<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Operator,
{
    let clause = Clause::AnExportAndAnImportKeepWhatStepsCarried;
    clause.judged(
        async {
            let (_place, from, a, era) = opened(factory).await?;
            let first = carrying(&from, (&a, era, EMPTY), (Item::Task, "t1"), 3, "h1").await?;
            carrying(&from, (&a, era, first), (Item::Ending, "t1"), 4, "h2").await?;
            let before = carried(&from, &a).await?;
            let mut kept = Kept::default();
            export(&from, &mut kept).await?;
            let (_into_place, into, _, into_era) = opened(factory).await?;
            import(&into, &mut kept.cut(ODD), after(into_era)).await?;
            let due = at_era(&before, after(into_era));
            judge::equal(
                "what steps carried, after the import",
                &carried(&into, &a).await?,
                &due,
            )?;
            let on = due.0.head;
            let last = (&a, after(into_era), on);
            let now = carrying(&into, last, (Item::Joined, "m1"), 5, "h3").await?;
            let (mut head, mut worked, mut begun) = due;
            head.served
                .push(served(&seat_in(&a, "s1"), Item::Joined, "m1"));
            (head.head, worked.head, begun.head) = (now, now, now);
            worked.at = Some(Time(5));
            begun.count += 1;
            judge::equal(
                "what steps carried, after the step that follows the import",
                &carried(&into, &a).await?,
                &(head, worked, begun),
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a restore puts back what steps served, the work under each hold and the holds begun
/// at each region as the backup held them, and nothing carried after it. It is not run on a store
/// that lacks a backup.
///
/// Two steps of the space `a` each serve an item to `s1`, carry work under `h` and key a hold at
/// the seat `s`, and are backed up; a third does the same after the backup. The restore, of the
/// bytes cut otherwise than they were written, at the era after the store's, gives back at that
/// era what the store read at the backup: the first two items served to `s1`, the second work
/// under `h`, and 2 holds begun at `s`.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_restore_keeps_what_steps_carried_up_to_its_backup<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Operator,
{
    let clause = Clause::ARestoreKeepsWhatStepsCarriedUpToItsBackup;
    clause.judged(
        async {
            let Some((_place, store, a, era)) = backed(factory).await? else {
                return Ok(Ran::Lacked(Capability::Backup));
            };
            let first = carrying(&store, (&a, era, EMPTY), (Item::Task, "t1"), 3, "h1").await?;
            let second = carrying(&store, (&a, era, first), (Item::Ending, "t1"), 4, "h2").await?;
            let before = carried(&store, &a).await?;
            let mut kept = Kept::default();
            backup(&store, &mut kept).await?;
            carrying(&store, (&a, era, second), (Item::Joined, "m9"), 5, "h3").await?;
            restore(&store, &mut kept.cut(ODD), after(era)).await?;
            let due = at_era(&before, after(era));
            judge::equal(
                "what steps carried, after the restore",
                &carried(&store, &a).await?,
                &due,
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}
