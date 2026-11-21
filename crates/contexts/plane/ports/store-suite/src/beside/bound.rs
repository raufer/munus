// SPDX-License-Identifier: Apache-2.0
//! The clause of the bound on a store's numbers: a generation, a revision, a time, an era and an
//! interval of seats' first and last points are below 2^63, and a step, a read or a signal that
//! names a greater one is refused whole.

use kernel::shape::ledger::{Bookmark, Name, Signal, Space, Time};
use kernel::shape::seats::Region;
use store::{Beside, By, Era, Error, Guard, Keys, Ledger, Step};

use super::{Clause, begun, value};
use crate::calls::{commit, found, head_is, read, unwritten};
use crate::factory::answered;
use crate::fixture::{EMPTY, at, author, entry, fact, id, space, step};
use crate::{Broken, Factory, Ran, judge};

/// The least number a store's integer does not hold: 2^63.
const PAST: u64 = 1 << 63;

/// The largest number a store's integer holds.
const LARGEST: u64 = PAST - 1;

/// Holds that a step, a read or a signal that names a generation, a revision, a time, an era or
/// an interval's first or last point not below 2^63 is refused whole as `too_large`, before a
/// stale era or a moved head, and writes nothing, and that one just below it is kept.
///
/// After one step, steps of one entry on its head each name one number at 2^63: the era, the
/// head expected, an entry's generation, its revision and its time, a guard's time, a fact's
/// due time, and the first and the last point of an interval a fact covers; each is committed as
/// it is, beside a stale era, and on a moved head. Each is refused as `too_large`, and the head,
/// the entries and the facts are as before. A read by an interval up to 2^63 is refused as
/// `too_large`. A value of a signal, and a last time the plane could admit, whose time or due
/// time is 2^63, and a value decided at a generation or a revision of 2^63, are refused as
/// `too_large`, and the value kept before reads still. A step whose fact covers an interval up to
/// 2^63 - 1, a signal's value decided at 2^63 - 1 and a last time at 2^63 - 1 are each kept and
/// read back, the fact by a read by the interval's last point.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_number_past_a_store_s_integer_is_refused_whole<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::ANumberPastAStoreSIntegerIsRefusedWhole;
    clause.judged(
        async {
            let (_place, store, s, era) = begun(factory).await?;
            let on = at(1, 1);
            let named = |name: &str, place, time| {
                let made = entry(place, time, &author("p"), name, name.as_bytes());
                step(&s, era, on, vec![made], Vec::new())
            };
            for past in too_large(&named, era) {
                judge::refused(&commit(&store, past).await, Error::TooLarge)?;
            }
            head_is(&store, &s, on).await?;
            let refused = ["era", "expected", "generation", "revision", "time", "guard"];
            unwritten(&store, &s, &refused).await?;
            for covered in ["due", "from", "to"] {
                unwritten(&store, &s, &[covered]).await?;
                found(&store, &s, By::Fact(id(covered)), &[]).await?;
            }
            let past = read(&store, &s, By::Region(slots(LARGEST, PAST))).await;
            let refused = past.map_err(|found| found.ends_with("answered `too_large`"));
            judge::equal(
                "a read by an interval up to 2^63",
                &refused.err(),
                &Some(true),
            )?;
            let mut largest = named("largest", at(2, LARGEST), LARGEST);
            let mut keys = due(LARGEST);
            keys.regions = vec![slots(0, LARGEST)];
            largest.facts = vec![fact("largest", b"largest", keys)];
            judge::landed(&commit(&store, largest).await, at(2, LARGEST))?;
            let kept = [("largest", b"largest".as_slice())];
            found(&store, &s, By::Fact(id("largest")), &kept).await?;
            let last = By::Region(slots(LARGEST - 1, LARGEST));
            found(&store, &s, last, &kept).await?;
            let (t, beat) = (id("t"), Signal::Heartbeat);
            let kept = value(5, "kept", Some(6));
            answered("keep", store.keep(&s, beat, &t, kept.clone(), on).await)?;
            let past = [
                (value(PAST, "past", None), on),
                (value(5, "due past", Some(PAST)), on),
                (value(7, "decided past", Some(8)), at(PAST, 1)),
                (value(7, "decided past", Some(8)), at(1, PAST)),
            ];
            for (past, decided) in past {
                let refused = store.keep(&s, beat, &t, past, decided).await;
                judge::equal("a value past 2^63, kept", &refused, &Err(Error::TooLarge))?;
            }
            let last = answered("signal", store.signal(&s, beat, &t).await)?;
            judge::equal("the value kept before one past 2^63", &last, &Some(kept))?;
            let below = value(LARGEST, "largest", Some(LARGEST));
            let decided = at(LARGEST, LARGEST);
            answered(
                "keep",
                store.keep(&s, beat, &t, below.clone(), decided).await,
            )?;
            let last = answered("signal", store.signal(&s, beat, &t).await)?;
            judge::equal("the value kept at 2^63 - 1", &last, &Some(below))?;
            last_able(&store, &s).await
        }
        .await,
    )
}

/// Returns the steps of one entry on the head at (1, 1) that each name one number at 2^63, each
/// as it is, beside a stale era, and on a moved head, so that a number left unchecked is answered
/// by the check that comes after the bound.
fn too_large(named: &impl Fn(&str, Bookmark, u64) -> Step, era: Era) -> Vec<Step> {
    let mut past_era = named("era", at(1, 2), 1);
    past_era.era = Era(PAST);
    let mut expected = named("expected", at(1, 2), 1);
    expected.expected = at(PAST, 1);
    let mut guard = named("guard", at(1, 2), 1);
    guard.signals = vec![Guard {
        signal: Signal::Heartbeat,
        about: id("t"),
        at: Time(PAST),
    }];
    let mut due_past = named("due", at(1, 2), 1);
    due_past.facts = vec![fact("due", b"due", due(PAST))];
    let covering = |region| Keys {
        regions: vec![region],
        ..Keys::default()
    };
    let mut from_past = named("from", at(1, 2), 1);
    from_past.facts = vec![fact("from", b"from", covering(slots(PAST, PAST + 1)))];
    let mut to_past = named("to", at(1, 2), 1);
    to_past.facts = vec![fact("to", b"to", covering(slots(0, PAST)))];
    let each = [
        past_era,
        expected,
        named("generation", at(PAST, 2), 1),
        named("revision", at(2, PAST), 1),
        named("time", at(1, 2), PAST),
        guard,
        due_past,
        from_past,
        to_past,
    ];
    each.into_iter()
        .flat_map(|past| {
            let mut stale = past.clone();
            stale.era = Era(stale.era.0.max(era.0).wrapping_add(1));
            let mut moved = past.clone();
            if moved.expected == at(1, 1) {
                moved.expected = EMPTY;
            }
            [past, stale, moved]
        })
        .collect()
}

/// Returns the numbered points of the type `slot` of the role `lock` in space `a` from `from` up
/// to and not including `to`.
fn slots(from: u64, to: u64) -> Region {
    Region::Interval {
        space: space("a"),
        role: Name("lock".to_owned()),
        within: Name("slot".to_owned()),
        from,
        to,
    }
}

/// Returns the keys of a fact due at the time given.
fn due(at: u64) -> Keys {
    Keys {
        due: Some(Time(at)),
        ..Keys::default()
    }
}

/// Holds that a last time the plane could admit at 2^63 is refused as `too_large`, the one kept
/// before reading still, and that one at 2^63 - 1 is kept.
async fn last_able<B: Beside>(store: &B, s: &Space) -> Result<Ran, String> {
    answered("keep_last_able", store.keep_last_able(s, Time(7)).await)?;
    let refused = store.keep_last_able(s, Time(PAST)).await;
    judge::equal(
        "a last time past 2^63, kept",
        &refused,
        &Err(Error::TooLarge),
    )?;
    let last = answered("last_able", store.last_able(s).await)?;
    judge::equal(
        "the last time kept before one past 2^63",
        &last,
        &Some(Time(7)),
    )?;
    answered(
        "keep_last_able",
        store.keep_last_able(s, Time(LARGEST)).await,
    )?;
    let last = answered("last_able", store.last_able(s).await)?;
    judge::equal(
        "the last time kept at 2^63 - 1",
        &last,
        &Some(Time(LARGEST)),
    )?;
    Ok(Ran::Held)
}
