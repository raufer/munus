// SPDX-License-Identifier: Apache-2.0
//! The clauses of what takes no revision across the operator's calls, and of a signal decided at
//! a place a restore lost.

use kernel::shape::ledger::{Bookmark, Id, Name, Signal, Space, Time};
use kernel::shape::machine::{Refusal, Values};
use store::{
    Beside, Capability, Courier, Due, Era, Followers, Kept as Value, Keys, Ledger, Operator,
};

use super::bytes::{Kept, ODD};
use super::{Clause, after, backed, backup, export, import, restore};
use crate::calls::{commit, opened};
use crate::factory::answered;
use crate::fixture::{at, author, entry, fact, step};
use crate::{Broken, Factory, Ran, judge};

/// Returns the refusal every clause here counts.
fn refusal() -> Refusal {
    Refusal {
        code: Name("not_holder".to_owned()),
        rule: None,
        values: Values::None,
    }
}

/// Returns a signal's value, kept at a time, stating a due time.
fn value(at: u64, said: &str, due: u64) -> Value {
    Value {
        at: Time(at),
        value: said.as_bytes().to_vec(),
        due: Some(Time(due)),
    }
}

/// Returns the follower every clause here saves a cursor for.
fn follower() -> Name {
    Name("indexer".to_owned())
}

/// What takes no revision, as one store holds it for space `a`: the heartbeat about `t`, the
/// last time the plane could admit and the follower's cursor.
type Beside3 = (Option<Value>, Option<Time>, Option<Bookmark>);

/// Returns what a store holds beside the ledger of `a`, but its counts.
async fn beside<S: Beside + Followers>(store: &S, a: &Space) -> Result<Beside3, String> {
    let t = Id("t".to_owned());
    let signal = answered("signal", store.signal(a, Signal::Heartbeat, &t).await)?;
    let able = answered("last_able", store.last_able(a).await)?;
    let cursor = answered("cursor", store.cursor(&follower(), a).await)?;
    Ok((signal, able, cursor))
}

/// Keeps, for `a`, a heartbeat about `t`, a last time the plane could admit and the follower's
/// cursor, each as `n` says.
async fn keep<S: Beside + Followers>(store: &S, a: &Space, n: u64) -> Result<(), String> {
    let t = Id("t".to_owned());
    let kept = value(n, &format!("beat {n}"), 100 + n);
    let decided = at(1, 1);
    answered(
        "keep",
        store.keep(a, Signal::Heartbeat, &t, kept, decided).await,
    )?;
    answered("keep_last_able", store.keep_last_able(a, Time(n)).await)?;
    answered("save", store.save(&follower(), a, at(1, n)).await)
}

/// Counts the refusal `n` times for `a`, and returns the last count.
async fn count<S: Beside>(store: &S, a: &Space, n: u64) -> Result<u64, String> {
    let mut last = 0;
    for _ in 0..n {
        last = answered("count", store.count(a, &refusal(), &author("p")).await)?;
    }
    Ok(last)
}

/// Returns the values `keep` keeps for `n`, as read back.
fn kept_for(n: u64) -> Beside3 {
    (
        Some(value(n, &format!("beat {n}"), 100 + n)),
        Some(Time(n)),
        Some(at(1, n)),
    )
}

/// Holds that a restore puts back a signal's last value, the last time the plane could admit and
/// a follower's cursor as the backup held them, and never takes a count of refusals back (§9,
/// clauses 3 and 4).
///
/// One step is committed in `a`, then a heartbeat, a last time and a cursor are kept and a
/// refusal is counted twice; they are backed up, then each is kept again and the refusal counted
/// once more. Restored into the same store, the three read as the backup held them, and the
/// count, at 3 before the restore, gives 4 next. Restored into a new place, which counted it
/// once, the backup's larger count stands and gives 3 next. It is not run on a store that lacks a
/// backup.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_restore_puts_back_what_takes_no_revision_but_never_a_count<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Followers + Operator,
{
    let clause = Clause::ARestorePutsBackWhatTakesNoRevisionButNeverACount;
    clause.judged(
        async {
            let Some((_place, store, a, era)) = backed(factory).await? else {
                return Ok(Ran::Lacked(Capability::Backup));
            };
            let made = entry(at(1, 1), 1, &author("p"), "made", b"made");
            judge::landed(
                &commit(&store, step(&a, era, at(0, 0), vec![made], Vec::new())).await,
                at(1, 1),
            )?;
            keep(&store, &a, 2).await?;
            count(&store, &a, 2).await?;
            let mut kept = Kept::default();
            backup(&store, &mut kept).await?;
            keep(&store, &a, 3).await?;
            judge::equal(
                "the count before the restore",
                &count(&store, &a, 1).await?,
                &3,
            )?;
            restore(&store, &mut kept.cut(ODD), after(era)).await?;
            judge::equal(
                "what takes no revision after the restore",
                &beside(&store, &a).await?,
                &kept_for(2),
            )?;
            judge::equal(
                "the count after the restore",
                &count(&store, &a, 1).await?,
                &4,
            )?;
            let (_into_place, into, _, into_era) = opened(factory).await?;
            count(&into, &a, 1).await?;
            restore(&into, &mut kept.as_written(), after(into_era)).await?;
            judge::equal(
                "what a new place holds after the restore",
                &beside(&into, &a).await?,
                &kept_for(2),
            )?;
            judge::equal(
                "a new place's count after the restore",
                &count(&into, &a, 1).await?,
                &3,
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that an export and an import carry a signal's last value, the last time the plane could
/// admit and a follower's cursor, in place of any the store imported into kept, and never take a
/// count of refusals back.
///
/// One step is committed in `a`, then a heartbeat, a last time and a cursor are kept and a
/// refusal is counted twice, and the store is exported. A new place keeps others for `a` and
/// counts the refusal five times, holding no ledger; the export is imported there at the era after
/// its own. The three read as the exported store held them, and the count gives 6 next. Another
/// new place, which counted it once, takes the export's larger count and gives 3 next.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn an_export_and_an_import_carry_what_takes_no_revision_but_never_take_a_count_back<
    F: Factory,
>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Followers + Operator,
{
    let clause = Clause::AnExportAndAnImportCarryWhatTakesNoRevisionButNeverTakeACountBack;
    clause.judged(
        async {
            let (_place, from, a, era) = opened(factory).await?;
            let made = entry(at(1, 1), 1, &author("p"), "made", b"made");
            judge::landed(
                &commit(&from, step(&a, era, at(0, 0), vec![made], Vec::new())).await,
                at(1, 1),
            )?;
            keep(&from, &a, 2).await?;
            count(&from, &a, 2).await?;
            let mut kept = Kept::default();
            export(&from, &mut kept).await?;
            let (_into_place, into, _, into_era) = opened(factory).await?;
            keep(&into, &a, 9).await?;
            count(&into, &a, 5).await?;
            import(&into, &mut kept.cut(ODD), after(into_era)).await?;
            judge::equal(
                "what takes no revision after the import",
                &beside(&into, &a).await?,
                &kept_for(2),
            )?;
            judge::equal(
                "the count after the import",
                &count(&into, &a, 1).await?,
                &6,
            )?;
            let (_other_place, other, _, other_era) = opened(factory).await?;
            count(&other, &a, 1).await?;
            import(&other, &mut kept.as_written(), after(other_era)).await?;
            judge::equal(
                "a new place's count after the import",
                &count(&other, &a, 1).await?,
                &3,
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Returns the step at `on` of one entry at `place`, which moves `f` to fall due at `due`, or
/// moves no fact where `due` is none.
fn moving(a: &Space, era: Era, (on, place): (Bookmark, Bookmark), due: Option<u64>) -> store::Step {
    let made = entry(
        place,
        place.revision.0,
        &author("p"),
        &format!("r{}", place.revision.0),
        b"step",
    );
    let facts = due.map_or_else(Vec::new, |due| {
        let keys = Keys {
            due: Some(Time(due)),
            ..Keys::default()
        };
        vec![fact("f", b"f", keys)]
    });
    step(a, era, on, vec![made], facts)
}

/// Holds that after a restore each fact falls due as the backup holds it, and a signal decided at
/// a place the restore lost moves no due time, before the plane's entry of the restore and after.
///
/// In `a`, a step at (1, 1) makes `f` due at 100 and one at (1, 2) moves nothing; they are backed
/// up; a step at (1, 3) moves `f` to 300. After the restore `f` is due at 100. A heartbeat about
/// `f` decided at (1, 3), which the restore lost, stating 50 moves nothing; nor, after the plane's
/// entry at (2, 4) on the restored head, does one decided there stating 40. One decided at (1, 2),
/// which the backup holds, stating 60 moves `f` to 60, and one decided at (2, 4) stating 70 to 70.
/// It is not run on a store that lacks a backup.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_signal_decided_at_a_place_a_restore_lost_moves_no_due_time<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Courier + Operator,
{
    let clause = Clause::ASignalDecidedAtAPlaceARestoreLostMovesNoDueTime;
    clause.judged(
        async {
            let Some((_place, store, a, era)) = backed(factory).await? else {
                return Ok(Ran::Lacked(Capability::Backup));
            };
            judge::landed(
                &commit(&store, moving(&a, era, (at(0, 0), at(1, 1)), Some(100))).await,
                at(1, 1),
            )?;
            judge::landed(
                &commit(&store, moving(&a, era, (at(1, 1), at(1, 2)), None)).await,
                at(1, 2),
            )?;
            let mut kept = Kept::default();
            backup(&store, &mut kept).await?;
            judge::landed(
                &commit(&store, moving(&a, era, (at(1, 2), at(1, 3)), Some(300))).await,
                at(1, 3),
            )?;
            let begun = after(era);
            restore(&store, &mut kept.as_written(), begun).await?;
            let due = |at: u64| {
                vec![Due {
                    space: a.clone(),
                    about: Id("f".to_owned()),
                    at: Time(at),
                }]
            };
            let f = Id("f".to_owned());
            let beats = [
                ("restored", None, 100),
                ("decided at (1, 3), lost", Some((at(1, 3), 50)), 100),
                ("the plane's entry", None, 100),
                (
                    "decided at (1, 3) after the plane's entry",
                    Some((at(1, 3), 40)),
                    100,
                ),
                ("decided at (1, 2), backed up", Some((at(1, 2), 60)), 60),
                ("decided at (2, 4)", Some((at(2, 4), 70)), 70),
            ];
            for (what, beat, expected) in beats {
                if let Some((decided, stated)) = beat {
                    let kept = value(stated, "beat", stated);
                    answered(
                        "keep",
                        store.keep(&a, Signal::Heartbeat, &f, kept, decided).await,
                    )?;
                } else if what == "the plane's entry" {
                    let own = entry(at(2, 4), 3, &author("p"), "restore", b"restore");
                    judge::landed(
                        &commit(&store, step(&a, begun, at(1, 2), vec![own], Vec::new())).await,
                        at(2, 4),
                    )?;
                }
                let listed = answered("due", store.due(Time(1000), None, 10).await)?;
                judge::equal(
                    &format!("what is due after {what}"),
                    &listed,
                    &due(expected),
                )?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}
