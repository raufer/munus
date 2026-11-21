// SPDX-License-Identifier: Apache-2.0
//! The clauses of a signal: its last value kept, no revision for it, and the commit that rests
//! on one.

use kernel::shape::ledger::{Id, Signal, Space, Time};
use store::{Beside, Guard, Kept, Ledger};

use super::{Clause, begun, resting, value};
use crate::calls::{commit, head_is, unwritten};
use crate::factory::{answered, fresh};
use crate::fixture::{EMPTY, at, id, space};
use crate::{Broken, Factory, Ran, judge};

/// Returns a signal's last value, or what the store answered in place of it.
async fn last<B: Beside>(
    store: &B,
    s: &Space,
    signal: Signal,
    about: &Id,
) -> Result<Option<Kept>, String> {
    answered("signal", store.signal(s, signal, about).await)
}

/// Keeps a signal's value, decided at the empty head, or says what the store answered in place
/// of it: no thing these clauses name has a due time to move.
async fn keep<B: Beside>(
    store: &B,
    s: &Space,
    signal: Signal,
    about: &Id,
    kept: Kept,
) -> Result<(), String> {
    answered("keep", store.keep(s, signal, about, kept, EMPTY).await)
}

/// Holds that a signal's last value is kept in place of the one before, whatever its time, for
/// each signal, each thing it names and each space (§1.3).
///
/// Nothing is kept before a first value; a value kept is read back whole, its due time with it;
/// a later one takes its place, and so does one whose time is earlier than the one kept, since a
/// store keeps what it is given and decides nothing. Another signal of the same thing, the same
/// signal of another thing, and the same signal in another space each have none.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_signal_keeps_its_last_value<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::ASignalKeepsItsLastValue;
    clause.judged(
        async {
            let (_place, store) = fresh(factory).await?;
            let (a, b, t1, t2) = (space("a"), space("b"), id("t1"), id("t2"));
            let heartbeat = |s: &str| format!("the heartbeat of `t1` in `a`, {s}");
            let never = last(&store, &a, Signal::Heartbeat, &t1).await?;
            judge::equal(&heartbeat("never kept"), &never, &None)?;
            for (at, said, due) in [
                (5, "first", Some(9)),
                (6, "second", None),
                (4, "earlier", Some(8)),
            ] {
                let kept = value(at, said, due);
                keep(&store, &a, Signal::Heartbeat, &t1, kept.clone()).await?;
                let found = last(&store, &a, Signal::Heartbeat, &t1).await?;
                judge::equal(
                    &heartbeat(&format!("after the value at {at} was kept")),
                    &found,
                    &Some(kept),
                )?;
            }
            let others = [
                (&a, Signal::Progress, &t1, "the progress of `t1` in `a`"),
                (&a, Signal::Heartbeat, &t2, "the heartbeat of `t2` in `a`"),
                (&b, Signal::Heartbeat, &t1, "the heartbeat of `t1` in `b`"),
            ];
            for (s, signal, about, what) in others {
                judge::equal(what, &last(&store, s, signal, about).await?, &None)?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a signal takes no revision (§1.3; §9, clause 7).
///
/// After one step, a signal is kept twice: the head reads as it was, and a step on that head
/// lands at the next revision.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_signal_takes_no_revision<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::ASignalTakesNoRevision;
    clause.judged(
        async {
            let (_place, store, s, era) = begun(factory).await?;
            for (n, said) in [(1, "beat"), (2, "beat again")] {
                keep(
                    &store,
                    &s,
                    Signal::Heartbeat,
                    &id("t1"),
                    value(n, said, None),
                )
                .await?;
            }
            head_is(&store, &s, at(1, 1)).await?;
            let two = resting(&s, era, at(1, 1), "two", Vec::new());
            judge::landed(&commit(&store, two).await, at(1, 2))?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a commit that rests on a signal lands only while the value it was read at is the
/// last, and names each signal that changed, in the order of its guards (§1.3).
///
/// A step that rests on a heartbeat at the time of its kept value lands. Once a later heartbeat
/// is kept, a step that rests on the earlier one, beside a progress that did not change, is told
/// the heartbeat alone moved, and writes nothing; so is one that rests on a value later than the
/// one kept, one with no entry, which is refused for its signal before its form, and one that
/// rests on a signal of which no value was ever kept. With both signals changed, each is named
/// in the order the step names its guards. The same step on a moved head is told the head
/// moved, since no signal is checked then; and a step that rests on the last heartbeat lands.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_commit_that_rests_on_a_signal_lands_only_while_it_is_unchanged<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::ACommitThatRestsOnASignalLandsOnlyWhileItIsUnchanged;
    clause.judged(
        async {
            let (_place, store, s, era) = begun(factory).await?;
            let t = id("t1");
            let guard = |signal, at| Guard {
                signal,
                about: t.clone(),
                at: Time(at),
            };
            keep(&store, &s, Signal::Heartbeat, &t, value(5, "beat", None)).await?;
            keep(&store, &s, Signal::Progress, &t, value(3, "half", None)).await?;
            let on_five = resting(&s, era, at(1, 1), "two", vec![guard(Signal::Heartbeat, 5)]);
            judge::landed(&commit(&store, on_five).await, at(1, 2))?;
            keep(&store, &s, Signal::Heartbeat, &t, value(7, "beat", None)).await?;
            let heartbeat = vec![(Signal::Heartbeat, t.clone())];
            let both = vec![guard(Signal::Heartbeat, 5), guard(Signal::Progress, 3)];
            let mut no_entry = resting(&s, era, at(1, 2), "three", both.clone());
            no_entry.entries.clear();
            let moved = [
                resting(&s, era, at(1, 2), "three", both.clone()),
                resting(
                    &s,
                    era,
                    at(1, 2),
                    "three",
                    vec![guard(Signal::Heartbeat, 9)],
                ),
                no_entry,
            ];
            for stale in moved {
                judge::moved_signals(&commit(&store, stale).await, heartbeat.clone())?;
            }
            let wait = vec![Guard {
                signal: Signal::Wait,
                about: id("never"),
                at: Time(1),
            }];
            let never = resting(&s, era, at(1, 2), "three", wait);
            judge::moved_signals(
                &commit(&store, never).await,
                vec![(Signal::Wait, id("never"))],
            )?;
            keep(&store, &s, Signal::Progress, &t, value(4, "more", None)).await?;
            for guards in [both.clone(), both.iter().rev().cloned().collect()] {
                let changed = guards
                    .iter()
                    .map(|guard| (guard.signal, guard.about.clone()))
                    .collect();
                let stale = resting(&s, era, at(1, 2), "three", guards);
                judge::moved_signals(&commit(&store, stale).await, changed)?;
            }
            unwritten(&store, &s, &["three"]).await?;
            let on_moved_head = resting(&s, era, at(1, 1), "three", both);
            judge::moved_head(&commit(&store, on_moved_head).await, at(1, 2))?;
            let on_seven = resting(
                &s,
                era,
                at(1, 2),
                "three",
                vec![guard(Signal::Heartbeat, 7)],
            );
            judge::landed(&commit(&store, on_seven).await, at(1, 3))?;
            Ok(Ran::Held)
        }
        .await,
    )
}
