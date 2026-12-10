// SPDX-License-Identifier: Apache-2.0
//! The clauses of the turns across the operator's calls: an export and an import, and a backup
//! and a restore.

use kernel::shape::ledger::{Bookmark, Id, Space};
use store::{Beside, Capability, Era, Keep, Ledger, Operator, Turn, TurnBy};

use super::kept::turning;
use super::{Clause, ended, key, pulled, read, turn, written_over};
use crate::calls::{commit, opened};
use crate::fixture::{EMPTY, at};
use crate::operator::{after, backed, backup, bytes, export, import, restore};
use crate::{Broken, Factory, Ran, judge};

/// The turns the clauses keep before the operator's call: `u` of `r1`, ended by a step, which
/// fetched `t1` and `t2`, and `v` of `r2`, open, which a pull kept, and which fetched `t1`.
fn kept() -> (Turn, Turn) {
    (
        ended(turn(("r1", "u"), &[("t1", 1), ("t2", 1)], "u ended")),
        turn(("r2", "v"), &[("t1", 1)], "v open"),
    )
}

/// Keeps the turns of [`kept`] in the space `a`, by a step on the empty head and a pull, and
/// returns the head after the step.
async fn keeping<S: Ledger + Beside>(store: &S, a: &Space, era: Era) -> Result<Bookmark, String> {
    let (u, v) = kept();
    judge::landed(
        &commit(
            store,
            turning(a, era, EMPTY, "u", vec![written_over(u, None)]),
        )
        .await,
        at(1, 1),
    )?;
    judge::equal(
        "the pull of `v`",
        &pulled(store, a, &v, None).await?,
        &Keep::Kept,
    )?;
    Ok(at(1, 1))
}

/// Holds that the turns read back as they were kept, by each key, at the era and the head given.
async fn reads_back<L: Ledger>(
    store: &L,
    a: &Space,
    (era, head): (Era, Bookmark),
    (u, v): (&Turn, &Turn),
) -> Result<(), String> {
    let id = |text: &str| Id(text.to_owned());
    let reads = [
        (key("r1", "u"), vec![u.clone()]),
        (key("r2", "v"), vec![v.clone()]),
        (TurnBy::Fetched(id("t1")), vec![u.clone(), v.clone()]),
        (TurnBy::Fetched(id("t2")), vec![u.clone()]),
        (TurnBy::Open(id("r1")), Vec::new()),
        (TurnBy::Open(id("r2")), vec![v.clone()]),
    ];
    for (by, turns) in reads {
        let due = store::Turns { era, head, turns };
        judge::equal(
            &format!("the turns by {by:?}"),
            &read(store, a, by).await?,
            &due,
        )?;
    }
    Ok(())
}

/// Holds that the turns read back alike after an export and an import, by each key, and that a
/// pull after it keeps over what was imported.
///
/// In the space `a`, a step keeps `u` of `r1`, ended, which fetched `t1` and `t2`, and a pull keeps
/// `v` of `r2`, open, which fetched `t1`. The export, imported into a new place at the era after
/// that place's, cut otherwise than it was written, reads back by each key as it was kept, at that
/// era and at the step's head; a pull there of `v` over the `v` imported keeps it.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn an_export_and_an_import_keep_the_turns<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Operator,
{
    let clause = Clause::AnExportAndAnImportKeepTheTurns;
    clause.judged(
        async {
            let (_place, from, a, era) = opened(factory).await?;
            let head = keeping(&from, &a, era).await?;
            let mut kept_bytes = bytes::Kept::default();
            export(&from, &mut kept_bytes).await?;
            let (_into_place, into, _, into_era) = opened(factory).await?;
            import(&into, &mut kept_bytes.cut(bytes::ODD), after(into_era)).await?;
            let (u, v) = kept();
            reads_back(&into, &a, (after(into_era), head), (&u, &v)).await?;
            let moved = turn(("r2", "v"), &[("t1", 1), ("t3", 1)], "v moved");
            let over = pulled(&into, &a, &moved, Some(&v)).await?;
            judge::equal("the pull over the `v` imported", &over, &Keep::Kept)?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a restore puts back the turns as the backup held them, and nothing a step or a pull
/// kept after it. It is not run on a store that lacks a backup.
///
/// In the space `a`, a step keeps `u` and a pull keeps `v`, as the export's clause does, and the
/// store is backed up; then a pull moves `v` and a step keeps `x` of `r3`. The restore, of the
/// bytes cut otherwise than they were written, at the era after the store's, reads back by each
/// key as the backup held them, and `x` reads none.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_restore_keeps_the_turns_as_its_backup_held_them<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Operator,
{
    let clause = Clause::ARestoreKeepsTheTurnsAsItsBackupHeldThem;
    clause.judged(
        async {
            let Some((_place, store, a, era)) = backed(factory).await? else {
                return Ok(Ran::Lacked(Capability::Backup));
            };
            let head = keeping(&store, &a, era).await?;
            let mut kept_bytes = bytes::Kept::default();
            backup(&store, &mut kept_bytes).await?;
            let (u, v) = kept();
            let moved = turn(("r2", "v"), &[("t1", 1), ("t3", 1)], "v moved");
            judge::equal(
                "the pull after the backup",
                &pulled(&store, &a, &moved, Some(&v)).await?,
                &Keep::Kept,
            )?;
            let x = turn(("r3", "x"), &[], "x open");
            judge::landed(
                &commit(
                    &store,
                    turning(&a, era, head, "x", vec![written_over(x, None)]),
                )
                .await,
                at(1, 2),
            )?;
            restore(&store, &mut kept_bytes.cut(bytes::ODD), after(era)).await?;
            reads_back(&store, &a, (after(era), head), (&u, &v)).await?;
            let none = store::Turns {
                era: after(era),
                head,
                turns: Vec::new(),
            };
            judge::equal(
                "`x` after the restore",
                &read(&store, &a, key("r3", "x")).await?,
                &none,
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}
