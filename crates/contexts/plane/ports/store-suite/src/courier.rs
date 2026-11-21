// SPDX-License-Identifier: Apache-2.0
//! The clauses of the courier: what is due by a time, in every space and by the index of due
//! time, against the time asked and never the store's own clock (§8.2).
//!
//! Each clause writes facts with their due times, or keeps signals with the next due time of
//! their value, and asks what is due after each stage, twice, since nothing reserves an item. A
//! fact falls due by its own key, and a signal by its last value's; how the two combine for one
//! thing is not settled, so no clause names a thing by both. What the clauses write and ask is
//! a plan, in `plan`, which the suite's own tests hold against what a right store answers.

mod plan;

use kernel::shape::ledger::Time;
use store::{Beside, By, Courier, Keys, Ledger};

use crate::calls::{Clock, commit, found_at, opened};
use crate::fixture::{EMPTY, at, author, entry, fact, space, step};
use crate::{Broken, Factory, Ran, Run, judge};

/// How far past the store's time the far fact falls due.
const FAR: u64 = 1_000_000;

/// Names each clause of the courier, as its function is named.
///
/// # Examples
///
/// ```
/// use munus_store_suite::courier::Clause;
///
/// assert_eq!(Clause::ALL.len(), 5);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// [`what_is_due_is_read_by_the_time_asked_and_never_the_store_s_clock`].
    WhatIsDueIsReadByTheTimeAskedAndNeverTheStoreSClock,
    /// [`what_is_due_comes_earliest_first_across_spaces_at_most_the_limit`].
    WhatIsDueComesEarliestFirstAcrossSpacesAtMostTheLimit,
    /// [`what_is_due_follows_each_step_that_moves_it_and_nothing_reserves_it`].
    WhatIsDueFollowsEachStepThatMovesItAndNothingReservesIt,
    /// [`a_signal_s_next_due_time_is_due_until_its_next_value_moves_it`].
    ASignalSNextDueTimeIsDueUntilItsNextValueMovesIt,
    /// [`a_read_by_due_time_answers_the_facts_of_the_space_due_by_it`].
    AReadByDueTimeAnswersTheFactsOfTheSpaceDueByIt,
}

impl Clause {
    /// Every member, in the order the clauses run.
    pub const ALL: &'static [Self] = &[
        Self::WhatIsDueIsReadByTheTimeAskedAndNeverTheStoreSClock,
        Self::WhatIsDueComesEarliestFirstAcrossSpacesAtMostTheLimit,
        Self::WhatIsDueFollowsEachStepThatMovesItAndNothingReservesIt,
        Self::ASignalSNextDueTimeIsDueUntilItsNextValueMovesIt,
        Self::AReadByDueTimeAnswersTheFactsOfTheSpaceDueByIt,
    ];

    /// Returns the clause's name, which is its function's.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::WhatIsDueIsReadByTheTimeAskedAndNeverTheStoreSClock => {
                "what_is_due_is_read_by_the_time_asked_and_never_the_store_s_clock"
            }
            Self::WhatIsDueComesEarliestFirstAcrossSpacesAtMostTheLimit => {
                "what_is_due_comes_earliest_first_across_spaces_at_most_the_limit"
            }
            Self::WhatIsDueFollowsEachStepThatMovesItAndNothingReservesIt => {
                "what_is_due_follows_each_step_that_moves_it_and_nothing_reserves_it"
            }
            Self::ASignalSNextDueTimeIsDueUntilItsNextValueMovesIt => {
                "a_signal_s_next_due_time_is_due_until_its_next_value_moves_it"
            }
            Self::AReadByDueTimeAnswersTheFactsOfTheSpaceDueByIt => {
                "a_read_by_due_time_answers_the_facts_of_the_space_due_by_it"
            }
        }
    }

    /// Returns the sentence the clause holds.
    #[must_use]
    pub const fn holds(self) -> &'static str {
        match self {
            Self::WhatIsDueIsReadByTheTimeAskedAndNeverTheStoreSClock => {
                "what is due is what falls due at or before the time asked, earlier or later than \
                 the store's own clock (§8.2)"
            }
            Self::WhatIsDueComesEarliestFirstAcrossSpacesAtMostTheLimit => {
                "what is due comes from every space, the earliest first, at most the limit asked"
            }
            Self::WhatIsDueFollowsEachStepThatMovesItAndNothingReservesIt => {
                "what is due follows each step that moves a fact's due time, a refused step moves \
                 none, and nothing reserves or expires an item (§9, clause 10)"
            }
            Self::ASignalSNextDueTimeIsDueUntilItsNextValueMovesIt => {
                "a signal's next due time, for a thing that carries no due fact, is due until the \
                 signal's next value moves it (§1.3)"
            }
            Self::AReadByDueTimeAnswersTheFactsOfTheSpaceDueByIt => {
                "a read by due time answers each fact of the space that falls due at or before \
                 the time, and no other"
            }
        }
    }

    // jscpd:ignore-start: every group judges a clause and runs it by its member in the same words
    /// Returns how the clause went, from what its body found.
    fn judged(self, found: Result<Ran, String>) -> Result<Ran, Broken> {
        crate::ran::judged(self.name(), self.holds(), found)
    }
}

/// Runs one clause of the courier on the stores the factory makes.
///
/// # Errors
///
/// [`Broken`] when the store does not hold the clause.
// jscpd:ignore-end
pub async fn run<F: Factory>(clause: Clause, factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Courier,
{
    match clause {
        Clause::WhatIsDueIsReadByTheTimeAskedAndNeverTheStoreSClock => {
            what_is_due_is_read_by_the_time_asked_and_never_the_store_s_clock(factory).await
        }
        Clause::WhatIsDueComesEarliestFirstAcrossSpacesAtMostTheLimit => {
            what_is_due_comes_earliest_first_across_spaces_at_most_the_limit(factory).await
        }
        Clause::WhatIsDueFollowsEachStepThatMovesItAndNothingReservesIt => {
            what_is_due_follows_each_step_that_moves_it_and_nothing_reserves_it(factory).await
        }
        Clause::ASignalSNextDueTimeIsDueUntilItsNextValueMovesIt => {
            a_signal_s_next_due_time_is_due_until_its_next_value_moves_it(factory).await
        }
        Clause::AReadByDueTimeAnswersTheFactsOfTheSpaceDueByIt => {
            a_read_by_due_time_answers_the_facts_of_the_space_due_by_it(factory).await
        }
    }
}

/// Runs every clause of the courier, in the order of [`Clause::ALL`], on the stores the factory
/// makes.
pub async fn every<F: Factory>(factory: &F) -> Run
where
    F::Opened: Ledger + Beside + Courier,
{
    let mut ran = Run::default();
    for clause in Clause::ALL {
        ran.push(clause.name(), run(*clause, factory).await);
    }
    ran
}

/// Carries a plan out on a new place: the store's time is read first, and each entry takes it.
async fn planned<F: Factory>(
    factory: &F,
    plan: impl FnOnce(Time) -> Vec<plan::Stage>,
) -> Result<Ran, String>
where
    F::Opened: Ledger + Beside + Courier,
{
    let (_place, store, _, era) = opened(factory).await?;
    let now = Clock::default().read(&store, "before the plan").await?;
    plan::carried(&store, era, now, &plan(now)).await?;
    Ok(Ran::Held)
}

/// Holds that what is due is what falls due at or before the time asked, earlier or later than
/// the store's own clock (§8.2).
///
/// Facts fall due at 1, 2 and 3, one a million seconds past the store's time, and one never.
/// Asked by 2, the store gives the first two, the one at 2 included; asked by the far time, all
/// four; asked by 0, none. A store that answers by its own clock in place of the time asked gives
/// another answer to one of these, whatever its clock reads.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn what_is_due_is_read_by_the_time_asked_and_never_the_store_s_clock<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Courier,
{
    let clause = Clause::WhatIsDueIsReadByTheTimeAskedAndNeverTheStoreSClock;
    let found = planned(factory, |now| plan::asked(now.0.saturating_add(FAR))).await;
    clause.judged(found)
}

/// Holds that what is due comes from every space, the earliest first, at most the limit asked.
///
/// Seven facts in two spaces fall due at interleaved times, two of them at one time. Asked with
/// a limit past them all, with one of seven, five, three and one, and by a time between them, the
/// store gives the earliest that many, in order, those due at one time in either order; no limit
/// cuts between two due at one time.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn what_is_due_comes_earliest_first_across_spaces_at_most_the_limit<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Courier,
{
    let clause = Clause::WhatIsDueComesEarliestFirstAcrossSpacesAtMostTheLimit;
    clause.judged(planned(factory, |_| plan::spread()).await)
}

/// Holds that what is due follows each step that moves a fact's due time, a refused step moves
/// none, and nothing reserves or expires an item (§9, clause 10).
///
/// Two facts fall due; a step moves one later, a step clears the other, a refused step would
/// make a third due and clear the first, and a step in another space makes one due there. After
/// each, what is due is asked twice, by a time past all of them: the same answer both times, of
/// exactly the due times the landed steps left.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn what_is_due_follows_each_step_that_moves_it_and_nothing_reserves_it<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Courier,
{
    let clause = Clause::WhatIsDueFollowsEachStepThatMovesItAndNothingReservesIt;
    clause.judged(planned(factory, |_| plan::moved()).await)
}

/// Holds that a signal's next due time, for a thing that carries no due fact, is due until the
/// signal's next value moves it (§1.3).
///
/// A heartbeat about a thing that no fact makes due is kept falling due at 5, then at 50, then at
/// 30, then with no due time, beside another in another space; after each, what is due names the
/// thing at its last value's due time alone, and none after the last. A heartbeat and a progress
/// about one thing, each with a due time, are each an item, until each is kept with none. How a
/// signal's due time and a fact's combine for one thing is not settled, so no thing here carries
/// a due fact.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_signal_s_next_due_time_is_due_until_its_next_value_moves_it<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Courier,
{
    let clause = Clause::ASignalSNextDueTimeIsDueUntilItsNextValueMovesIt;
    clause.judged(planned(factory, |_| plan::signalled()).await)
}

/// Holds that a read by due time answers each fact of the space that falls due at or before the
/// time, and no other.
///
/// Facts of one space fall due at 1, 2 and 3, one never, and a fact of another space at 1. A
/// read of the first space by 2 finds the two due by 2, at its head; by 3, the three; by 0, none;
/// the other space by 2 finds its own; a space with no entry finds none at the empty head.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_read_by_due_time_answers_the_facts_of_the_space_due_by_it<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Courier,
{
    let clause = Clause::AReadByDueTimeAnswersTheFactsOfTheSpaceDueByIt;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let b = space("b");
            let timed = |name: &str, due: Option<u64>| {
                let keys = Keys {
                    due: due.map(Time),
                    ..Keys::default()
                };
                fact(name, name.as_bytes(), keys)
            };
            let made = |name: &str| vec![entry(at(1, 1), 1, &author("p"), name, b"due")];
            let first = vec![
                timed("d1", Some(1)),
                timed("d2", Some(2)),
                timed("d3", Some(3)),
                timed("never", None),
            ];
            let answer = commit(&store, step(&a, era, EMPTY, made("a"), first)).await;
            judge::landed(&answer, at(1, 1))?;
            let other = vec![timed("e1", Some(1))];
            let answer = commit(&store, step(&b, era, EMPTY, made("b"), other)).await;
            judge::landed(&answer, at(1, 1))?;
            let by = |time| By::Due(Time(time));
            let two = [("d1", b"d1".as_slice()), ("d2", b"d2")];
            found_at(&store, &a, by(2), &two, at(1, 1)).await?;
            let three = [("d1", b"d1".as_slice()), ("d2", b"d2"), ("d3", b"d3")];
            found_at(&store, &a, by(3), &three, at(1, 1)).await?;
            found_at(&store, &a, by(0), &[], at(1, 1)).await?;
            found_at(&store, &b, by(2), &[("e1", b"e1")], at(1, 1)).await?;
            found_at(&store, &space("c"), by(2), &[], EMPTY).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}
