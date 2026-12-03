// SPDX-License-Identifier: Apache-2.0
//! The clause of the work under a hold: when it came, and the hold's due time it moves (§3.2).

use kernel::shape::ledger::{Bookmark, Id, Signal, Space, Time};
use store::{Beside, By, Era, Kept, Keys, Ledger, Step, Work};

use super::{Clause, work, worked_at};
use crate::calls::{commit, found, opened};
use crate::factory::answered;
use crate::fixture::{EMPTY, at, author, entry, fact, space, step};
use crate::{Broken, Factory, Ran, judge};

/// Returns a step of one entry on a head, carrying the work given.
fn working(
    s: &Space,
    era: Era,
    on: Bookmark,
    name: &str,
    worked: Option<kernel::shape::seats::Worked>,
) -> Step {
    let next = at(1, on.revision.0 + 1);
    let mut one = step(
        s,
        era,
        on,
        vec![entry(next, 1, &author("p"), name, name.as_bytes())],
        Vec::new(),
    );
    one.worked = worked;
    one
}

/// Keeps a heartbeat about the hold `h`, decided at a place, which next falls due at `due`.
async fn beat<B: Beside>(store: &B, s: &Space, decided: Bookmark, due: u64) -> Result<(), String> {
    let kept = Kept {
        at: Time(1),
        value: b"beat".to_vec(),
        due: Some(Time(due)),
    };
    answered(
        "keep",
        store
            .keep(s, Signal::Heartbeat, &Id("h".to_owned()), kept, decided)
            .await,
    )
}

/// Holds that the hold `h` falls due by `by` and not by the time before it, as the read by due
/// time finds it; `what` says when.
async fn due_at<L: Ledger>(store: &L, s: &Space, by: u64) -> Result<(), String> {
    found(store, s, By::Due(Time(by)), &[("h", b"h")]).await?;
    found(store, s, By::Due(Time(by - 1)), &[]).await?;
    Ok(())
}

/// Holds that the last work under a hold reads back, with the era and the head it was read at;
/// that the step that is the work moves the hold's due time to the work's, removing it where the
/// work states none, and is the hold's last move; and that a refused step keeps no work (§3.2).
///
/// A first step writes the hold `h`, due at 100, and the fact `g`, due at none. A second carries
/// work under `h` at 5, due at 50: `h` reads that work, and falls due by 50 and not by 49. A
/// heartbeat about `h` decided at the first step, due at 300, moves nothing, since the work's step
/// moved `h` after it; one decided at the second step, due at 30, moves `h` to 30. A third step
/// carries work under `h` at 7 that states no due time: `h` reads 7, and falls due at no time. A
/// fourth carries work under `ghost`, which the space does not hold: `ghost` reads its work at 9,
/// and nothing falls due. A step on a moved head carries work under `g` and is refused: `g` reads
/// no work. A fifth step writes `h`, due at 200, and is work under `h` at 8, due at 60: `h` falls due
/// by 60 and not by 59, since the work moves it after the step's own facts are written. In the space
/// `b`, a step carries work under `h` at 13 that states no due time: `a`'s `h` still reads 8 and
/// still falls due by 60. A hold never worked under reads none.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_work_under_a_hold_reads_back_and_moves_the_hold_s_due_time<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::TheWorkUnderAHoldReadsBackAndMovesTheHoldSDueTime;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let keyed = |due: Option<u64>| Keys {
                due: due.map(Time),
                ..Keys::default()
            };
            let mut first = working(&a, era, EMPTY, "one", None);
            first.facts = vec![
                fact("h", b"h", keyed(Some(100))),
                fact("g", b"g", keyed(None)),
            ];
            judge::landed(&commit(&store, first).await, at(1, 1))?;
            let second = working(&a, era, at(1, 1), "two", Some(work("h", 5, Some(50))));
            judge::landed(&commit(&store, second).await, at(1, 2))?;
            let read = |head, time: Option<u64>| Work {
                era,
                head,
                at: time.map(Time),
            };
            judge::equal(
                "the work under `h`",
                &worked_at(&store, &a, "h").await?,
                &read(at(1, 2), Some(5)),
            )?;
            due_at(&store, &a, 50).await?;
            beat(&store, &a, at(1, 1), 300).await?;
            due_at(&store, &a, 50).await?;
            beat(&store, &a, at(1, 2), 30).await?;
            due_at(&store, &a, 30).await?;

            let third = working(&a, era, at(1, 2), "three", Some(work("h", 7, None)));
            judge::landed(&commit(&store, third).await, at(1, 3))?;
            judge::equal(
                "the work under `h`",
                &worked_at(&store, &a, "h").await?,
                &read(at(1, 3), Some(7)),
            )?;
            found(&store, &a, By::Due(Time(1_000)), &[]).await?;
            let fourth = working(&a, era, at(1, 3), "four", Some(work("ghost", 9, Some(10))));
            judge::landed(&commit(&store, fourth).await, at(1, 4))?;
            judge::equal(
                "the work under `ghost`",
                &worked_at(&store, &a, "ghost").await?,
                &read(at(1, 4), Some(9)),
            )?;
            found(&store, &a, By::Due(Time(1_000)), &[]).await?;
            let late = working(&a, era, at(1, 3), "late", Some(work("g", 11, Some(5))));
            judge::moved_head(&commit(&store, late).await, at(1, 4))?;
            judge::equal(
                "the work under `g`",
                &worked_at(&store, &a, "g").await?,
                &read(at(1, 4), None),
            )?;
            found(&store, &a, By::Due(Time(1_000)), &[]).await?;

            let mut both = working(&a, era, at(1, 4), "both", Some(work("h", 8, Some(60))));
            both.facts = vec![fact("h", b"h", keyed(Some(200)))];
            judge::landed(&commit(&store, both).await, at(1, 5))?;
            due_at(&store, &a, 60).await?;

            let b = space("b");
            let beside = working(&b, era, EMPTY, "b", Some(work("h", 13, None)));
            judge::landed(&commit(&store, beside).await, at(1, 1))?;
            judge::equal(
                "the work under `h`",
                &worked_at(&store, &a, "h").await?,
                &read(at(1, 5), Some(8)),
            )?;
            judge::equal(
                "the work under `never`",
                &worked_at(&store, &a, "never").await?,
                &read(at(1, 5), None),
            )?;
            due_at(&store, &a, 60).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}
