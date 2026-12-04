// SPDX-License-Identifier: Apache-2.0
//! The clauses of the window a measure over live facts is read in, and of a number past what a
//! store's integer holds.

use kernel::shape::ledger::{Time, Window};
use store::{Error, Ledger};

use super::{Clause, counted, counting, counts, measure, of, writing};
use crate::calls::{commit, head_is, opened};
use crate::fixture::{EMPTY, at};
use crate::{Broken, Factory, Ran, judge};

/// The least number a store's integer does not hold, 2^63.
const PAST: u64 = 1 << 63;

/// Holds that a fact counts where the window given holds, read at a time, when it began to count,
/// as the reference model holds it (`kernel::ledger::measure::within`), one that began after the time
/// read included, and always where none is given (§1.4, §6.7).
///
/// A fact began to count at 10. Read at 20, a rolling window of 11 holds it and one of 10 does not;
/// at 10, one of 1 holds it and one of none does not; at 9, before it began, one of 100 holds it, as
/// the model counts it. A fixed window holds it from 10 up to 11, and not from 11, nor up to 10; one
/// from 0 up to 100 holds it read at 9. With no window it counts at 9 and at 20.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_window_holds_what_began_to_count_inside_it<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AWindowHoldsWhatBeganToCountInsideIt;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let made = vec![counting("f", vec![counts("m", "s", "f", 10)])];
            let made = writing(&a, era, EMPTY, "one", made);
            judge::landed(&commit(&store, made).await, at(1, 1))?;
            let rolling = |length| Some(Window::Rolling(Time(length)));
            let fixed = |from, to| {
                Some(Window::Fixed {
                    from: Time(from),
                    to: Time(to),
                })
            };
            let reads = [
                (rolling(11), 20, 1),
                (rolling(10), 20, 0),
                (rolling(1), 10, 1),
                (rolling(0), 10, 0),
                (rolling(100), 9, 1),
                (fixed(10, 11), 20, 1),
                (fixed(11, 20), 20, 0),
                (fixed(0, 10), 20, 0),
                (fixed(0, 100), 9, 1),
                (None, 9, 1),
                (None, 20, 1),
            ];
            for (window, now, count) in reads {
                let what = format!("the count in {window:?} at {now}");
                let found = counted(&store, &a, ("m", "s", window, now, None)).await?;
                judge::equal(&what, &found.count, &count)?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a step whose fact began to count at a time not below 2^63 is refused whole as
/// `too_large`, before a moved head, that one just below it lands, and that a read at such a time
/// or in a window of such a time is `too_large`.
///
/// On a space with no entry, a step whose fact began to count at 2^63 is refused, and so is the
/// same on a head that is not the space's: the head stays where it was. One at 2^63 less one lands
/// and counts. A read at 2^63 answers `too_large`, and so does one in a rolling window of 2^63 and in
/// a fixed one that ends there.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_number_past_a_store_s_integer_in_what_counts_is_refused_whole<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::ANumberPastAStoreSIntegerInWhatCountsIsRefusedWhole;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let since = |since| {
                let facts = vec![counting("f", vec![counts("m", "s", "f", since)])];
                writing(&a, era, EMPTY, "one", facts)
            };
            judge::refused(&commit(&store, since(PAST)).await, Error::TooLarge)?;
            let mut moved = since(PAST);
            moved.expected = at(1, 1);
            judge::refused(&commit(&store, moved).await, Error::TooLarge)?;
            head_is(&store, &a, EMPTY).await?;
            judge::landed(&commit(&store, since(PAST - 1)).await, at(1, 1))?;
            let kept = counted(&store, &a, ("m", "s", None, 1, None)).await?;
            judge::equal("the count of what began at 2^63 less one", &kept.count, &1)?;
            let fixed = Window::Fixed {
                from: Time(0),
                to: Time(PAST),
            };
            let reads = [
                (None, PAST),
                (Some(Window::Rolling(Time(PAST))), 1),
                (Some(fixed), 1),
            ];
            for (window, now) in reads {
                let group = (&measure("m"), of("s"));
                let read = store.counted(&a, (group.0, &group.1), window, Time(now), None);
                let what = format!("a read in {window:?} at {now}");
                let answer = read.await.map(|counted| counted.count);
                judge::equal(&what, &answer, &Err(Error::TooLarge))?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}
