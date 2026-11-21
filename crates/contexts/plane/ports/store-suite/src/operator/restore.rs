// SPDX-License-Identifier: Apache-2.0
//! The clauses of a backup and a restore, which a store that lacks a backup is not run on.

use store::{By, Capability, Error, Followers, Ledger, Operator};

use super::bytes::{Given, Kept, ODD};
use super::covered::{Covers, covered, keyed};
use super::{
    Clause, Taken, after, at_era, backed, backed_after, backup, holding, restore,
    taken_beside_a_writer,
};
use crate::calls::{Clock, commit, fed_whole, read, steps, unwritten};
use crate::factory::again;
use crate::fixture::{
    EMPTY, at, author, entries_of, entry, fed_of, head_after, ids, party, space, step, workload,
};
use crate::followers::feed;
use crate::judge;
use crate::{Broken, Factory, Ran};

/// Holds that a restore puts back what the backup holds, each space at the head the backup gave,
/// its ids with it, and begins the era it is given (§9, clause 4).
///
/// Five workload steps in one space and three in another, and in a third a step whose facts cover
/// a seat, a numbered seat, a prefix, a prefix under a numbered point, an interval and every seat
/// of a role, are backed up, the backup giving each
/// space's head; five more steps follow in the first, two in the second, and in the third a step
/// that moves those facts to cover nothing. The restore, of the bytes cut otherwise than they were
/// written, at the era after the store's, gives the backup's heads; the store then reads at that
/// era, each space at its head with its feed, its facts and the sum of the workload's measure as
/// they were at the backup, and in the third a read by overlap of each kind finds what the kernel
/// says overlaps it; the ids of the later steps in all three are unwritten, and the sixth step
/// lands again at that era. It is not run on a store that lacks a backup.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_restore_puts_back_what_a_backup_holds_and_begins_its_era<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers + Operator,
{
    let clause = Clause::ARestorePutsBackWhatABackupHoldsAndBeginsItsEra;
    clause.judged(
        async {
            let Some((_place, store, a, era)) = backed(factory).await? else {
                return Ok(Ran::Lacked(Capability::Backup));
            };
            let (b, c) = (space("b"), space("c"));
            steps(&store, &a, era, 1, 5).await?;
            steps(&store, &b, era, 1, 3).await?;
            let keys_at = keyed(&store, (&c, era), EMPTY, Covers::Regions).await?;
            let before = holding(&store, &["a", "b"]).await?;
            let mut kept = Kept::default();
            let heads = backup(&store, &mut kept).await?;
            let due = [
                (a.clone(), head_after(5)),
                (b.clone(), head_after(3)),
                (c.clone(), keys_at),
            ];
            judge::heads("the backup", &heads, &due)?;
            steps(&store, &a, era, 6, 10).await?;
            steps(&store, &b, era, 4, 5).await?;
            keyed(&store, (&c, era), keys_at, Covers::Nothing).await?;
            let restored = restore(&store, &mut kept.cut(ODD), after(era)).await?;
            judge::heads("the restore", &restored, &due)?;
            let now = holding(&store, &["a", "b"]).await?;
            judge::held("after the restore", &now, &at_era(&before, after(era)))?;
            covered(&store, &c, "after the restore").await?;
            for k in 6..=10 {
                unwritten(&store, &a, &ids(k)).await?;
            }
            for k in 4..=5 {
                unwritten(&store, &b, &ids(k)).await?;
            }
            unwritten(&store, &c, &["unkeyed"]).await?;
            steps(&store, &a, after(era), 6, 6).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a backup taken beside a writer is of each space at one revision, the head it
/// gives.
///
/// One writer commits sixty workload steps; once ten have landed, it waits for a backup to begin
/// on another handle, and the backup's first chunk waits for the writer's next commit, so that
/// the backup overlaps it, each wait bounded by the factory's patience. Restored after the writer has ended, the store holds the step that
/// the backup's head ends: its facts whole at that head, and its feed exactly the entries of the
/// steps up to it. It is not run on a store that lacks a backup.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_backup_is_at_one_revision_beside_a_writer<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers + Operator,
{
    let clause = Clause::ABackupIsAtOneRevisionBesideAWriter;
    clause.judged(
        async {
            let Some((place, writer, a, era)) = backed(factory).await? else {
                return Ok(Ran::Lacked(Capability::Backup));
            };
            let other = again(factory, &place).await?;
            let handles = (writer, &other);
            let (heads, kept) =
                taken_beside_a_writer(factory, handles, (&a, era), Taken::Backup).await?;
            restore(&other, &mut kept.cut(ODD), after(era)).await?;
            let k = judge::step_whole(&read(&other, &a, By::Party(party())).await?)?;
            judge::heads(
                "the backup beside a writer",
                &heads,
                &[(a.clone(), head_after(k))],
            )?;
            let fed = fed_whole(&other, &a, 100).await?;
            let due = fed_of(&entries_of(&a, era, 1, k));
            judge::fed(
                "the feed restored from a backup beside a writer",
                &fed,
                &due,
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that after a restore a step of the old era is refused, the revision goes on past every
/// revision issued before it, and time and the pair never run back (§1.1; P8, §11).
///
/// Five steps are backed up and five more follow; the store's time is read before the backup,
/// before the restore and after it, and never runs back. After the restore a step of the old era
/// is refused and writes nothing. The plane's entry of the restore, at the next generation and
/// one past the last revision issued before the restore, at the time of the last entry, lands on
/// the restored head; the feed from the head lost to the restore says the cursor is too old, and
/// from the restored head gives that entry alone. An entry after it at an earlier time is
/// refused, and one at the same time lands. It is not run on a store that lacks a backup.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn after_a_restore_the_order_and_the_time_go_on_and_never_back<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers + Operator,
{
    let clause = Clause::AfterARestoreTheOrderAndTheTimeGoOnAndNeverBack;
    clause.judged(
        async {
            let Some((_place, store, a, era)) = backed(factory).await? else {
                return Ok(Ran::Lacked(Capability::Backup));
            };
            let mut clock = Clock::default();
            let restored = steps(&store, &a, era, 1, 5).await?;
            clock.read(&store, "before the backup").await?;
            let mut kept = Kept::default();
            backup(&store, &mut kept).await?;
            let lost = steps(&store, &a, era, 6, 10).await?;
            clock.read(&store, "before the restore").await?;
            restore(&store, &mut kept.as_written(), after(era)).await?;
            clock.read(&store, "after the restore").await?;
            let stale = commit(&store, workload(&a, era, 6)).await;
            judge::refused(&stale, Error::StaleEra)?;
            unwritten(&store, &a, &ids(6)).await?;
            let p = author("p");
            let issued = lost.revision.0;
            let own = entry(at(2, issued + 1), 10, &p, "restore", b"restore");
            let first = step(&a, after(era), restored, vec![own.clone()], Vec::new());
            judge::landed(&commit(&store, first).await, own.at)?;
            judge::too_old(
                "the feed from the head the restore lost",
                &feed(&store, &a, lost, 10).await?,
                lost,
            )?;
            let what = "the feed from the restored head";
            let fed = judge::page(what, feed(&store, &a, restored, 10).await?, restored, 10)?;
            judge::fed(what, &fed, &fed_of(std::slice::from_ref(&own)))?;
            let behind = entry(at(2, issued + 2), 9, &p, "behind", b"behind");
            let behind = step(&a, after(era), own.at, vec![behind], Vec::new());
            judge::refused(&commit(&store, behind).await, Error::TimeBehind)?;
            let next = entry(at(2, issued + 2), 10, &p, "next", b"next");
            let next = step(&a, after(era), own.at, vec![next], Vec::new());
            judge::landed(&commit(&store, next).await, at(2, issued + 2))?;
            clock.read(&store, "after the restore's entries").await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a restore of an era not after the store's is refused, and puts nothing back.
///
/// Three steps are backed up, and the store restored from the backup at two eras past its own;
/// two more steps follow. A restore at that era, and at the era before it, are each refused as of
/// a stale era, and the store holds what it held, at its era. It is not run on a store that lacks
/// a backup.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_restore_of_an_era_not_after_the_store_s_is_refused_and_puts_nothing_back<
    F: Factory,
>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers + Operator,
{
    let clause = Clause::ARestoreOfAnEraNotAfterTheStoreSIsRefusedAndPutsNothingBack;
    clause.judged(
        async {
            let Some((_place, store, a, era)) = backed_after(factory, 3).await? else {
                return Ok(Ran::Lacked(Capability::Backup));
            };
            let mut kept = Kept::default();
            backup(&store, &mut kept).await?;
            let moved = after(after(era));
            restore(&store, &mut kept.as_written(), moved).await?;
            steps(&store, &a, moved, 4, 5).await?;
            let before = holding(&store, &["a"]).await?;
            for stale in [moved, after(era)] {
                let answer = store.restore(&mut kept.cut(ODD), stale).await;
                judge::refused_heads("the restore at a stale era", &answer, Error::StaleEra)?;
                let now = holding(&store, &["a"]).await?;
                judge::held("after a restore at a stale era", &now, &before)?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that what a sink or a supply answers stops a backup or a restore, bytes that are no
/// backup are unreadable, and a restore that fails puts nothing back.
///
/// A backup into a sink that cannot keep its first chunk answers that it is unavailable; one into
/// a sink that keeps it is taken, and two more steps follow. A restore from a supply that cannot
/// give its first chunk answers that it is unavailable; one from bytes that are no backup, and
/// one from no bytes at all, answer that they are unreadable. After each, the store holds what it
/// held, at its era. It is not run on a store that lacks a backup.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn what_the_sink_or_the_supply_answers_stops_a_backup_or_a_restore<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers + Operator,
{
    // jscpd:ignore-start: each clause behind a backup opens its place and says it lacks one alike
    let clause = Clause::WhatTheSinkOrTheSupplyAnswersStopsABackupOrARestore;
    clause.judged(
        async {
            let Some((_place, store, a, era)) = backed_after(factory, 3).await? else {
                return Ok(Ran::Lacked(Capability::Backup));
            };
            // jscpd:ignore-end
            let failed = store.backup(&mut Kept::failing(0)).await;
            judge::refused_heads("a backup into a failing sink", &failed, Error::Unavailable)?;
            let mut kept = Kept::default();
            backup(&store, &mut kept).await?;
            steps(&store, &a, era, 4, 5).await?;
            let before = holding(&store, &["a"]).await?;
            let supplies = [
                (
                    "a failing supply",
                    kept.cut(ODD).failing(0),
                    Error::Unavailable,
                ),
                (
                    "bytes that are no backup",
                    Given::nothing_kept(),
                    Error::Unreadable,
                ),
                ("no bytes at all", Given::default(), Error::Unreadable),
            ];
            for (what, mut supply, error) in supplies {
                let answer = store.restore(&mut supply, after(era)).await;
                judge::refused_heads(&format!("a restore from {what}"), &answer, error)?;
                let now = holding(&store, &["a"]).await?;
                judge::held(&format!("after a restore from {what}"), &now, &before)?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}
