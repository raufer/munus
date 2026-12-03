// SPDX-License-Identifier: Apache-2.0
//! The clause of a number past what a store's integer holds, in what a step carries and in a read
//! of the holds begun at an interval.

use kernel::shape::ledger::Name;
use kernel::shape::seats::{Region, Worked};
use store::{Error, Ledger, Work};

use super::{Clause, work, worked_at};
use crate::calls::{commit, head_is, opened};
use crate::fixture::{EMPTY, at, author, entry, step};
use crate::{Broken, Factory, Ran, judge};

/// The least number a store's integer does not hold, 2^63.
const PAST: u64 = 1 << 63;

/// Holds that a step whose work names a time or a due time not below 2^63 is refused whole as
/// `too_large`, before a moved head, and keeps nothing, that one just below it is kept, and that a read of the holds
/// begun at an interval whose first point is not below 2^63 is `too_large`.
///
/// On a space with no entry, a step carrying work under `h` at 2^63 is refused `too_large`, and
/// so is one carrying work under `h` at 1 that falls due at 2^63, and one carrying work at 2^63 on
/// a head that is not the space's, before the head is checked: the head stays where it was, and
/// `h` reads no work. A step carrying work at 2^63 less one lands, and `h` reads it. A read of the
/// holds begun at an interval from 2^63 answers `too_large`.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_number_past_a_store_s_integer_in_what_a_step_carries_is_refused_whole<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::ANumberPastAStoreSIntegerInWhatAStepCarriesIsRefusedWhole;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let carrying = |worked: Worked| {
                let mut one = step(
                    &a,
                    era,
                    EMPTY,
                    vec![entry(at(1, 1), 1, &author("p"), "w", b"w")],
                    Vec::new(),
                );
                one.worked = Some(worked);
                one
            };
            judge::refused(
                &commit(&store, carrying(work("h", PAST, None))).await,
                Error::TooLarge,
            )?;
            judge::refused(
                &commit(&store, carrying(work("h", 1, Some(PAST)))).await,
                Error::TooLarge,
            )?;
            let mut moved = carrying(work("h", PAST, None));
            moved.expected = at(1, 1);
            judge::refused(&commit(&store, moved).await, Error::TooLarge)?;
            head_is(&store, &a, EMPTY).await?;
            let none = Work {
                era,
                head: EMPTY,
                at: None,
            };
            judge::equal(
                "the work under `h`",
                &worked_at(&store, &a, "h").await?,
                &none,
            )?;
            judge::landed(
                &commit(&store, carrying(work("h", PAST - 1, None))).await,
                at(1, 1),
            )?;
            let kept = Work {
                era,
                head: at(1, 1),
                at: Some(kernel::shape::ledger::Time(PAST - 1)),
            };
            judge::equal(
                "the work under `h`",
                &worked_at(&store, &a, "h").await?,
                &kept,
            )?;
            let past = Region::Interval {
                space: a.clone(),
                role: Name("agent".to_owned()),
                within: Name("room".to_owned()),
                from: PAST,
                to: u64::MAX,
            };
            let answer = store.begun(&a, &past).await.map(|begun| begun.count);
            judge::equal(
                "a read of the holds begun from 2^63",
                &answer,
                &Err(Error::TooLarge),
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}
