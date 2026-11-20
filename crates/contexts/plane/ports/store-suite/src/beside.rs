// SPDX-License-Identifier: Apache-2.0
//! The clauses of what takes no revision: a signal's last value, a refusal's count, the last
//! time the plane could admit anything for a space, and the commit that rests on a signal (§1.3;
//! §9, clause 7).
//!
//! How a signal's next due time and a fact's own combine in what is due is the courier's, and is
//! not held here.

use kernel::shape::ledger::{Bookmark, Id, Name, Signal, Space, Time};
use kernel::shape::machine::Refusal;
use store::{Beside, Era, Guard, Kept, Ledger, Step};

use crate::calls::{head, opened, unwritten};
use crate::factory::{answered, fresh};
use crate::fixture::{EMPTY, at, author, entry, id, next, space, step};
use crate::{Broken, Factory, Ran, Run, judge};

/// Names each clause of what takes no revision, as its function is named.
///
/// # Examples
///
/// ```
/// use munus_store_suite::beside::Clause;
///
/// assert_eq!(Clause::ASignalTakesNoRevision.name(), "a_signal_takes_no_revision");
/// assert_eq!(Clause::ALL.len(), 5);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// [`a_signal_keeps_its_last_value`].
    ASignalKeepsItsLastValue,
    /// [`a_signal_takes_no_revision`].
    ASignalTakesNoRevision,
    /// [`a_refusal_is_counted_and_takes_no_revision`].
    ARefusalIsCountedAndTakesNoRevision,
    /// [`a_commit_that_rests_on_a_signal_lands_only_while_it_is_unchanged`].
    ACommitThatRestsOnASignalLandsOnlyWhileItIsUnchanged,
    /// [`the_last_time_the_plane_could_admit_is_kept_beside_the_ledger`].
    TheLastTimeThePlaneCouldAdmitIsKeptBesideTheLedger,
}

impl Clause {
    /// Every member, in the order the clauses run.
    pub const ALL: &'static [Self] = &[
        Self::ASignalKeepsItsLastValue,
        Self::ASignalTakesNoRevision,
        Self::ARefusalIsCountedAndTakesNoRevision,
        Self::ACommitThatRestsOnASignalLandsOnlyWhileItIsUnchanged,
        Self::TheLastTimeThePlaneCouldAdmitIsKeptBesideTheLedger,
    ];

    /// Returns the clause's name, which is its function's.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ASignalKeepsItsLastValue => "a_signal_keeps_its_last_value",
            Self::ASignalTakesNoRevision => "a_signal_takes_no_revision",
            Self::ARefusalIsCountedAndTakesNoRevision => {
                "a_refusal_is_counted_and_takes_no_revision"
            }
            Self::ACommitThatRestsOnASignalLandsOnlyWhileItIsUnchanged => {
                "a_commit_that_rests_on_a_signal_lands_only_while_it_is_unchanged"
            }
            Self::TheLastTimeThePlaneCouldAdmitIsKeptBesideTheLedger => {
                "the_last_time_the_plane_could_admit_is_kept_beside_the_ledger"
            }
        }
    }

    /// Returns the sentence the clause holds.
    #[must_use]
    pub const fn holds(self) -> &'static str {
        match self {
            Self::ASignalKeepsItsLastValue => {
                "a signal's last value is kept, for each signal, each thing it names and each \
                 space (§1.3)"
            }
            Self::ASignalTakesNoRevision => "a signal takes no revision (§1.3; §9, clause 7)",
            Self::ARefusalIsCountedAndTakesNoRevision => {
                "a refusal is counted by its code, its rule and its author, and takes no revision \
                 (§9, clause 7)"
            }
            Self::ACommitThatRestsOnASignalLandsOnlyWhileItIsUnchanged => {
                "a commit that rests on a signal lands only while its value is the one read, and \
                 names each signal that changed (§1.3)"
            }
            Self::TheLastTimeThePlaneCouldAdmitIsKeptBesideTheLedger => {
                "the last time the plane could admit anything for a space is kept, and takes no \
                 revision"
            }
        }
    }

    /// Returns how the clause went, from what its body found.
    fn judged(self, found: Result<Ran, String>) -> Result<Ran, Broken> {
        crate::ran::judged(self.name(), self.holds(), found)
    }
}

/// Runs one clause of what takes no revision on the stores the factory makes.
///
/// # Errors
///
/// [`Broken`] when the store does not hold the clause.
pub async fn run<F: Factory>(clause: Clause, factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    match clause {
        Clause::ASignalKeepsItsLastValue => a_signal_keeps_its_last_value(factory).await,
        Clause::ASignalTakesNoRevision => a_signal_takes_no_revision(factory).await,
        Clause::ARefusalIsCountedAndTakesNoRevision => {
            a_refusal_is_counted_and_takes_no_revision(factory).await
        }
        Clause::ACommitThatRestsOnASignalLandsOnlyWhileItIsUnchanged => {
            a_commit_that_rests_on_a_signal_lands_only_while_it_is_unchanged(factory).await
        }
        Clause::TheLastTimeThePlaneCouldAdmitIsKeptBesideTheLedger => {
            the_last_time_the_plane_could_admit_is_kept_beside_the_ledger(factory).await
        }
    }
}

/// Runs every clause of what takes no revision, in the order of [`Clause::ALL`], on the stores
/// the factory makes.
pub async fn every<F: Factory>(factory: &F) -> Run
where
    F::Opened: Ledger + Beside,
{
    let mut ran = Run::default();
    for clause in Clause::ALL {
        ran.push(clause.name(), run(*clause, factory).await);
    }
    ran
}

/// Returns a signal's value, which came at `at` and next falls due at `due`.
fn value(at: u64, said: &str, due: Option<u64>) -> Kept {
    Kept {
        at: Time(at),
        value: said.as_bytes().to_vec(),
        due: due.map(Time),
    }
}

/// Returns a new place and a handle on it, with the space `a` and the store's era, after one
/// step has landed there at revision 1.
async fn begun<F: Factory>(factory: &F) -> Result<(F::Place, F::Opened, Space, Era), String>
where
    F::Opened: Ledger,
{
    let (place, store, home, era) = opened(factory).await?;
    let first = resting(&home, era, EMPTY, "one", Vec::new());
    judge::landed(&store.commit(first).await, at(1, 1))?;
    Ok((place, store, home, era))
}

/// Returns a signal's last value, or what the store answered in place of it.
async fn last<B: Beside>(
    store: &B,
    s: &Space,
    signal: Signal,
    about: &Id,
) -> Result<Option<Kept>, String> {
    answered("signal", store.signal(s, signal, about).await)
}

/// Returns a step of one entry on a head, resting on the signals given.
fn resting(s: &Space, era: Era, on: Bookmark, name: &str, signals: Vec<Guard>) -> Step {
    let mut one = step(
        s,
        era,
        on,
        vec![entry(next(on), 1, &author("p"), name, name.as_bytes())],
        Vec::new(),
    );
    one.signals = signals;
    one
}

/// Holds that a signal's last value is kept, for each signal, each thing it names and each
/// space (§1.3).
///
/// Nothing is kept before a first value; a value kept is read back whole, its due time with it,
/// and a later one takes its place; another signal of the same thing, the same signal of
/// another thing, and the same signal in another space each have none.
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
            judge::equal(
                "a signal never kept",
                &last(&store, &a, Signal::Heartbeat, &t1).await?,
                &None,
            )?;
            let first = value(5, "first", Some(9));
            answered(
                "keep",
                store.keep(&a, Signal::Heartbeat, &t1, first.clone()).await,
            )?;
            judge::equal(
                "the signal kept",
                &last(&store, &a, Signal::Heartbeat, &t1).await?,
                &Some(first),
            )?;
            let second = value(6, "second", None);
            answered(
                "keep",
                store.keep(&a, Signal::Heartbeat, &t1, second.clone()).await,
            )?;
            judge::equal(
                "the signal kept again",
                &last(&store, &a, Signal::Heartbeat, &t1).await?,
                &Some(second),
            )?;
            for (s, signal, about) in [
                (&a, Signal::Progress, &t1),
                (&a, Signal::Heartbeat, &t2),
                (&b, Signal::Heartbeat, &t1),
            ] {
                judge::equal(
                    "a signal kept for another",
                    &last(&store, s, signal, about).await?,
                    &None,
                )?;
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
                answered(
                    "keep",
                    store
                        .keep(&s, Signal::Heartbeat, &id("t1"), value(n, said, None))
                        .await,
                )?;
            }
            judge::head(&head(&store, &s).await?, at(1, 1))?;
            judge::landed(
                &store
                    .commit(resting(&s, era, at(1, 1), "two", Vec::new()))
                    .await,
                at(1, 2),
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a refusal is counted by its code, its rule and its author, and takes no revision
/// (§9, clause 7).
///
/// One refusal counted twice counts 1 and then 2, and once more with other nearest names, 3: the
/// names are no part of what is counted. The same refusal under another rule, another code,
/// another author or in another space counts from 1. The head reads as it was.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_refusal_is_counted_and_takes_no_revision<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::ARefusalIsCountedAndTakesNoRevision;
    clause.judged(
        async {
            let (_place, store, a, _) = begun(factory).await?;
            let b = space("b");
            let refusal = |code: &str, rule: Option<&str>, nearest: &[&str]| Refusal {
                code: Name(code.to_owned()),
                rule: rule.map(|rule| Name(rule.to_owned())),
                nearest: nearest
                    .iter()
                    .map(|near| Name((*near).to_owned()))
                    .collect(),
            };
            let (p, q) = (author("p"), author("q"));
            let full = refusal("full", Some("places"), &[]);
            let counted = [
                (&a, full.clone(), &p, 1_u64),
                (&a, full.clone(), &p, 2),
                (&a, refusal("full", Some("places"), &["lock/x"]), &p, 3),
                (&a, refusal("full", None, &[]), &p, 1),
                (&a, refusal("not_found", Some("places"), &[]), &p, 1),
                (&a, full.clone(), &q, 1),
                (&b, full, &p, 1),
            ];
            for (s, refused, who, due) in counted {
                judge::equal(
                    "the count",
                    &answered("count", store.count(s, &refused, who).await)?,
                    &due,
                )?;
            }
            judge::head(&head(&store, &a).await?, at(1, 1))?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a commit that rests on a signal lands only while its value is the one read, and
/// names each signal that changed (§1.3).
///
/// A step that rests on a heartbeat at the time of its kept value lands. Once a later heartbeat
/// is kept, a step that rests on the earlier one, beside a progress that did not change, is told
/// the heartbeat alone moved, and writes nothing; the same step on a moved head is told the head
/// moved, since no signal is checked then; and a step that rests on the later heartbeat lands.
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
            answered(
                "keep",
                store
                    .keep(&s, Signal::Heartbeat, &t, value(5, "beat", None))
                    .await,
            )?;
            answered(
                "keep",
                store
                    .keep(&s, Signal::Progress, &t, value(3, "half", None))
                    .await,
            )?;
            let on_five = resting(&s, era, at(1, 1), "two", vec![guard(Signal::Heartbeat, 5)]);
            judge::landed(&store.commit(on_five).await, at(1, 2))?;
            answered(
                "keep",
                store
                    .keep(&s, Signal::Heartbeat, &t, value(7, "beat", None))
                    .await,
            )?;
            let both = vec![guard(Signal::Heartbeat, 5), guard(Signal::Progress, 3)];
            let stale = resting(&s, era, at(1, 2), "three", both.clone());
            judge::moved_signals(
                &store.commit(stale).await,
                vec![(Signal::Heartbeat, t.clone())],
            )?;
            unwritten(&store, &s, &["three"]).await?;
            let moved = resting(&s, era, at(1, 1), "three", both);
            judge::moved_head(&store.commit(moved).await, at(1, 2))?;
            let on_seven = resting(
                &s,
                era,
                at(1, 2),
                "three",
                vec![guard(Signal::Heartbeat, 7)],
            );
            judge::landed(&store.commit(on_seven).await, at(1, 3))?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that the last time the plane could admit anything for a space is kept, and takes no
/// revision.
///
/// None is kept before the first; a time kept is read back, and a later one takes its place;
/// another space has none; and the head reads as it was.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_last_time_the_plane_could_admit_is_kept_beside_the_ledger<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::TheLastTimeThePlaneCouldAdmitIsKeptBesideTheLedger;
    clause.judged(
        async {
            let (_place, store, a, _) = begun(factory).await?;
            let b = space("b");
            let last = |s| store.last_able(s);
            judge::equal(
                "the last time kept before any",
                &answered("last_able", last(&a).await)?,
                &None,
            )?;
            for kept in [10, 12] {
                answered("keep_last_able", store.keep_last_able(&a, Time(kept)).await)?;
                judge::equal(
                    "the last time kept",
                    &answered("last_able", last(&a).await)?,
                    &Some(Time(kept)),
                )?;
            }
            judge::equal(
                "the last time of another space",
                &answered("last_able", last(&b).await)?,
                &None,
            )?;
            judge::head(&head(&store, &a).await?, at(1, 1))?;
            Ok(Ran::Held)
        }
        .await,
    )
}
