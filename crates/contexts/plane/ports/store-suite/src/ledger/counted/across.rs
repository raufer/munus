// SPDX-License-Identifier: Apache-2.0
//! The clauses of what counts across the operator's calls: an export and an import, and a backup
//! and a restore.

use kernel::shape::ledger::{Space, Time, Window};
use store::{Capability, Counted, Era, Ledger, Operator};

use super::{Clause, counted, counting, counts, writing};
use crate::calls::{commit, opened};
use crate::fixture::{EMPTY, at};
use crate::operator::{after, backed, backup, bytes::Kept, bytes::ODD, export, import, restore};
use crate::{Broken, Factory, Ran, judge};

/// Commits the step in `a` that makes `e` and `f`, which each count `x` since 10, and `g`, which
/// counts `y` since 20, in one group, and `h`, which counts `x` in another measure: two facts on one
/// id, so that a store that keeps a fact's id in place of the id it counts counts three.
async fn counted_in<L: Ledger>(store: &L, (a, era): (&Space, Era)) -> Result<(), String> {
    let facts = vec![
        counting("e", vec![counts("m", "s", "x", 10)]),
        counting("f", vec![counts("m", "s", "x", 10)]),
        counting("g", vec![counts("m", "s", "y", 20)]),
        counting("h", vec![counts("n", "s", "x", 10)]),
    ];
    let made = writing(a, era, EMPTY, "one", facts);
    judge::landed(&commit(store, made).await, at(1, 1))
}

/// Commits the step in `a` after the first, in which `g` counts in nothing.
async fn moved<L: Ledger>(store: &L, (a, era): (&Space, Era)) -> Result<(), String> {
    let made = vec![counting("g", Vec::new())];
    let made = writing(a, era, at(1, 1), "two", made);
    judge::landed(&commit(store, made).await, at(1, 2))
}

/// Returns what the store counts in `a` at 25: in `m` with no window, in a rolling window of 10 that
/// holds `g`'s time and not `f`'s, and without `g`; and in `n`.
async fn read<L: Ledger>(store: &L, a: &Space) -> Result<[Counted; 4], String> {
    let rolling = Some(Window::Rolling(Time(10)));
    Ok([
        counted(store, a, ("m", "s", None, 25, None)).await?,
        counted(store, a, ("m", "s", rolling, 25, None)).await?,
        counted(store, a, ("m", "s", None, 25, Some("g"))).await?,
        counted(store, a, ("n", "s", None, 25, None)).await?,
    ])
}

/// Returns the counts given, as they read at an era and a revision of generation 1.
fn due(era: Era, revision: u64, each: [u64; 4]) -> [Counted; 4] {
    each.map(|count| Counted {
        era,
        head: at(1, revision),
        count,
    })
}

/// Holds that what each fact counts in reads back alike after an export and an import, at the era
/// the import began, and that a step after it moves it.
///
/// A step makes four facts that count in two measures since two times, two of them one id. Its
/// export, imported into a new place at the era after that place's, cut otherwise than it was
/// written, counts there as it did: 2 with no window, the two facts on one id counted once, 1 in a
/// window, 1 without a fact, 1 in the other measure. A step there in which the one that counts `y`
/// counts in nothing leaves 1, none, 1 and 1.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn an_export_and_an_import_keep_what_counts<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Operator,
{
    let clause = Clause::AnExportAndAnImportKeepWhatCounts;
    clause.judged(
        async {
            let (_place, from, a, era) = opened(factory).await?;
            counted_in(&from, (&a, era)).await?;
            let mut kept = Kept::default();
            export(&from, &mut kept).await?;
            let (_into_place, into, _, into_era) = opened(factory).await?;
            let era = after(into_era);
            import(&into, &mut kept.cut(ODD), era).await?;
            let whole = due(era, 1, [2, 1, 1, 1]);
            judge::equal(
                "what counts after the import",
                &read(&into, &a).await?,
                &whole,
            )?;
            moved(&into, (&a, era)).await?;
            let after = due(era, 2, [1, 0, 1, 1]);
            judge::equal("what counts a step later", &read(&into, &a).await?, &after)?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a restore puts back what each fact counted in as the backup held it, and nothing
/// after it. It is not run on a store that lacks a backup.
///
/// A step makes four facts that count, two of them one id, and is backed up; a second, after the
/// backup, states that one counts in nothing. The restore, at the era after the store's, counts as at the backup.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_restore_keeps_what_counted_at_its_backup<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Operator,
{
    let clause = Clause::ARestoreKeepsWhatCountedAtItsBackup;
    clause.judged(
        async {
            let Some((_place, store, a, era)) = backed(factory).await? else {
                return Ok(Ran::Lacked(Capability::Backup));
            };
            counted_in(&store, (&a, era)).await?;
            let mut kept = Kept::default();
            backup(&store, &mut kept).await?;
            moved(&store, (&a, era)).await?;
            restore(&store, &mut kept.cut(ODD), after(era)).await?;
            let whole = due(after(era), 1, [2, 1, 1, 1]);
            judge::equal(
                "what counts after the restore",
                &read(&store, &a).await?,
                &whole,
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}
