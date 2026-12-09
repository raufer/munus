// SPDX-License-Identifier: Apache-2.0
//! The clauses of the courier: what is due by a time, in every space and by the index of due
//! time, against the time asked and never the store's own clock (§8.2).
//!
//! The list has one order, of due time, space and id, and is read on after an item, so that a
//! space whose items stand first never hides the spaces after it. A fact has one due time at
//! most, so it is one item of the due list: a step makes, moves or
//! removes it, and a signal kept with a due time moves one that stands, where the fact's last step
//! is at or before the bookmark the signal was decided at. Each clause writes facts with their due
//! times and keeps signals, and asks what is due after each stage, twice, since nothing reserves
//! an item, and of each space by due time where the answer is whole. What the clauses write and
//! ask is a plan, in `plan`, which the suite's own tests hold against what a right store answers
//! and against each wrong rule they name.

mod plan;

use kernel::shape::ledger::Time;
use store::{Beside, By, Courier, Due, Error, Keys, Ledger};

use crate::calls::{Clock, commit, found_at, opened, read};
use crate::factory::answered;
use crate::fixture::{EMPTY, at, author, entry, fact, id, space, step};
use crate::{Broken, Factory, Ran, Run, judge};

/// How far past the store's time the far fact falls due.
const FAR: u64 = 1_000_000;

/// The least number a store's integer does not hold: 2^63.
const PAST: u64 = 1 << 63;

/// Names each clause of the courier, as its function is named.
///
/// # Examples
///
/// ```
/// use munus_store_suite::courier::Clause;
///
/// assert_eq!(Clause::ALL.len(), 8);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// [`what_is_due_is_read_by_the_time_asked_and_never_the_store_s_clock`].
    WhatIsDueIsReadByTheTimeAskedAndNeverTheStoreSClock,
    /// [`what_is_due_comes_earliest_first_across_spaces_at_most_the_limit`].
    WhatIsDueComesEarliestFirstAcrossSpacesAtMostTheLimit,
    /// [`what_is_due_is_read_on_after_an_item_in_the_order_of_due_time_space_and_id`].
    WhatIsDueIsReadOnAfterAnItemInTheOrderOfDueTimeSpaceAndId,
    /// [`what_is_due_follows_each_step_that_moves_it_and_nothing_reserves_it`].
    WhatIsDueFollowsEachStepThatMovesItAndNothingReservesIt,
    /// [`a_signal_moves_its_fact_s_due_time_where_the_fact_has_not_moved_since_it_was_decided`].
    ASignalMovesItsFactSDueTimeWhereTheFactHasNotMovedSinceItWasDecided,
    /// [`a_signal_never_makes_or_removes_a_fact_s_due_time`].
    ASignalNeverMakesOrRemovesAFactSDueTime,
    /// [`every_kind_of_signal_about_one_fact_moves_its_one_item`].
    EveryKindOfSignalAboutOneFactMovesItsOneItem,
    /// [`a_read_by_due_time_answers_the_facts_of_the_space_due_by_it`].
    AReadByDueTimeAnswersTheFactsOfTheSpaceDueByIt,
}

impl Clause {
    /// Every member, in the order the clauses run.
    pub const ALL: &'static [Self] = &[
        Self::WhatIsDueIsReadByTheTimeAskedAndNeverTheStoreSClock,
        Self::WhatIsDueComesEarliestFirstAcrossSpacesAtMostTheLimit,
        Self::WhatIsDueIsReadOnAfterAnItemInTheOrderOfDueTimeSpaceAndId,
        Self::WhatIsDueFollowsEachStepThatMovesItAndNothingReservesIt,
        Self::ASignalMovesItsFactSDueTimeWhereTheFactHasNotMovedSinceItWasDecided,
        Self::ASignalNeverMakesOrRemovesAFactSDueTime,
        Self::EveryKindOfSignalAboutOneFactMovesItsOneItem,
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
            Self::WhatIsDueIsReadOnAfterAnItemInTheOrderOfDueTimeSpaceAndId => {
                "what_is_due_is_read_on_after_an_item_in_the_order_of_due_time_space_and_id"
            }
            Self::WhatIsDueFollowsEachStepThatMovesItAndNothingReservesIt => {
                "what_is_due_follows_each_step_that_moves_it_and_nothing_reserves_it"
            }
            Self::ASignalMovesItsFactSDueTimeWhereTheFactHasNotMovedSinceItWasDecided => {
                "a_signal_moves_its_fact_s_due_time_where_the_fact_has_not_moved_since_it_was_decided"
            }
            Self::ASignalNeverMakesOrRemovesAFactSDueTime => {
                "a_signal_never_makes_or_removes_a_fact_s_due_time"
            }
            Self::EveryKindOfSignalAboutOneFactMovesItsOneItem => {
                "every_kind_of_signal_about_one_fact_moves_its_one_item"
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
                 the store's own clock, and a time past 2^63 is too large (§8.2)"
            }
            Self::WhatIsDueComesEarliestFirstAcrossSpacesAtMostTheLimit => {
                "what is due comes from every space, the earliest first, at most the limit asked"
            }
            Self::WhatIsDueIsReadOnAfterAnItemInTheOrderOfDueTimeSpaceAndId => {
                "what is due comes in the order of due time, then space, then id, each by its \
                 bytes, from the start and after an item, whether the list holds the item or not, \
                 at most the limit asked, and an item's time past 2^63 is too large (§8.2)"
            }
            Self::WhatIsDueFollowsEachStepThatMovesItAndNothingReservesIt => {
                "what is due follows each step that makes, moves or removes a fact's due time, a \
                 refused step moves none, and nothing reserves or expires an item (§9, clause 10)"
            }
            Self::ASignalMovesItsFactSDueTimeWhereTheFactHasNotMovedSinceItWasDecided => {
                "a signal moves its fact's due time, earlier or later, where the fact's last step \
                 is at or before the bookmark it was decided at, and otherwise is kept and moves \
                 nothing (§1.3)"
            }
            Self::ASignalNeverMakesOrRemovesAFactSDueTime => {
                "a signal never makes or removes a fact's due time: one that states none, one \
                 about a fact with none or about no fact, and a late one about a fact a step \
                 cleared move nothing (§1.3)"
            }
            Self::EveryKindOfSignalAboutOneFactMovesItsOneItem => {
                "every kind of signal about one fact moves its one item of the due list, the last \
                 kept standing (§1.3)"
            }
            Self::AReadByDueTimeAnswersTheFactsOfTheSpaceDueByIt => {
                "a read by due time answers each fact of the space whose due time has come by the \
                 time, and no other, and a time past 2^63 is too large"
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
        Clause::WhatIsDueIsReadOnAfterAnItemInTheOrderOfDueTimeSpaceAndId => {
            what_is_due_is_read_on_after_an_item_in_the_order_of_due_time_space_and_id(factory)
                .await
        }
        Clause::WhatIsDueFollowsEachStepThatMovesItAndNothingReservesIt => {
            what_is_due_follows_each_step_that_moves_it_and_nothing_reserves_it(factory).await
        }
        Clause::ASignalMovesItsFactSDueTimeWhereTheFactHasNotMovedSinceItWasDecided => {
            a_signal_moves_its_fact_s_due_time_where_the_fact_has_not_moved_since_it_was_decided(
                factory,
            )
            .await
        }
        Clause::ASignalNeverMakesOrRemovesAFactSDueTime => {
            a_signal_never_makes_or_removes_a_fact_s_due_time(factory).await
        }
        Clause::EveryKindOfSignalAboutOneFactMovesItsOneItem => {
            every_kind_of_signal_about_one_fact_moves_its_one_item(factory).await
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
/// the store's own clock, and that a time past 2^63 is too large (§8.2).
///
/// Facts fall due at 1, 2 and 3, one a million seconds past the store's time, and one never.
/// Asked by 2, the store gives the first two, the one at 2 included; asked by the far time, all
/// four; asked by 0, none. A store that answers by its own clock in place of the time asked gives
/// another answer to one of these, whatever its clock reads. Asked by 2^63 - 1 it gives all four,
/// and by 2^63 it answers `too_large`.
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
    let found = async {
        let (_place, store, _, era) = opened(factory).await?;
        let now = Clock::default().read(&store, "before the plan").await?;
        let far = now.0.saturating_add(FAR);
        let stages = plan::asked(far);
        plan::carried(&store, era, now, &stages).await?;
        let all = stages
            .first()
            .and_then(|stage| stage.asks.get(1))
            .map_or_else(Vec::new, plan::answer);
        let largest = answered("due", store.due(Time(PAST - 1), None, 100).await)?;
        judge::due("what is due by 2^63 - 1", &largest, &all)?;
        let past = store.due(Time(PAST), None, 100).await;
        judge::equal("what is due by 2^63", &past, &Err(Error::TooLarge))?;
        Ok(Ran::Held)
    };
    clause.judged(found.await)
}

/// Holds that what is due comes from every space, the earliest first, at most the limit asked.
///
/// Seven facts in two spaces fall due at interleaved times, two of them at one time. Asked with
/// a limit past them all, with one of seven, five, three and one, and by a time between them, the
/// store gives the earliest that many, in order, the two due at one time in the order of their
/// spaces.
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

/// Holds that what is due comes in the order of due time, then space, then id, each by its bytes,
/// from the start and after an item, whether the list holds the item or not, at most the limit
/// asked, and that an item's time past 2^63 is too large (§8.2).
///
/// Eleven facts in four spaces fall due at 10, 20, 30 and 40, two to four at each: the ids of
/// those at 30 in the other order from their spaces, and at 40 names of upper and lower case and
/// beyond ASCII, whose order by their bytes is no collation's. Asked from the start, the store
/// gives the eleven in that order, and at limits that cut a time's items, the first that many of
/// it; after an item before them all, the eleven; after an item of the list, those after it;
/// after one the list does not hold, those after where it would stand; at a limit, by an earlier
/// time, and after the last, what comes after it of those. Asked after an item due at 2^63 it
/// answers `too_large`.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn what_is_due_is_read_on_after_an_item_in_the_order_of_due_time_space_and_id<
    F: Factory,
>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Courier,
{
    let clause = Clause::WhatIsDueIsReadOnAfterAnItemInTheOrderOfDueTimeSpaceAndId;
    let found = async {
        let (_place, store, _, era) = opened(factory).await?;
        let now = Clock::default().read(&store, "before the plan").await?;
        plan::carried(&store, era, now, &plan::read_on()).await?;
        let past = Due {
            space: space("a"),
            about: id("a1"),
            at: Time(PAST),
        };
        let refused = store.due(Time(1000), Some(&past), 10).await;
        judge::equal(
            "what is due after an item at 2^63",
            &refused,
            &Err(Error::TooLarge),
        )?;
        Ok(Ran::Held)
    };
    clause.judged(found.await)
}

/// Holds that what is due follows each step that makes, moves or removes a fact's due time, a
/// refused step moves none, and nothing reserves or expires an item (§9, clause 10).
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

/// Holds that a signal moves its fact's due time, earlier or later, where the fact's last step
/// is at or before the bookmark it was decided at, and otherwise is kept and moves nothing
/// (§1.3).
///
/// A heartbeat decided at its fact's last move moves the due time later; one decided at a later
/// head, after a step that moved another fact, moves it earlier; one decided before a step that
/// moved its fact moves nothing, nor does one decided before a step that stated the same due time
/// again; one decided before a refused step moves it, since a refused step moves nothing; after a
/// step that began a later generation, one decided there moves it and one decided at a greater
/// revision of the earlier generation moves nothing; and one about a fact of another space moves
/// nothing. A fact of the same id in another space is never moved. Every value is kept and read
/// back.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_signal_moves_its_fact_s_due_time_where_the_fact_has_not_moved_since_it_was_decided<
    F: Factory,
>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Courier,
{
    let clause = Clause::ASignalMovesItsFactSDueTimeWhereTheFactHasNotMovedSinceItWasDecided;
    clause.judged(planned(factory, |_| plan::moves()).await)
}

/// Holds that a signal never makes or removes a fact's due time (§1.3).
///
/// A heartbeat that states no due time leaves its fact's; heartbeats and a progress about a fact
/// with no due time, and a heartbeat about no fact, list nothing; heartbeats about a fact whose
/// due time a step cleared, decided after that step or before it, bring nothing back; and a step
/// that then makes a due time for a fact about which values were kept lists the step's alone.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_signal_never_makes_or_removes_a_fact_s_due_time<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Courier,
{
    let clause = Clause::ASignalNeverMakesOrRemovesAFactSDueTime;
    clause.judged(planned(factory, |_| plan::kept_alone()).await)
}

/// Holds that every kind of signal about one fact moves its one item of the due list, the last
/// kept standing (§1.3).
///
/// A heartbeat and then a progress about one fact, each stating a due time, leave one item at the
/// progress's time, under a limit of one too; the heartbeat kept stating none leaves it there;
/// and the heartbeat stating another time moves it again.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn every_kind_of_signal_about_one_fact_moves_its_one_item<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Courier,
{
    let clause = Clause::EveryKindOfSignalAboutOneFactMovesItsOneItem;
    clause.judged(planned(factory, |_| plan::kinds()).await)
}

/// Holds that a read by due time answers each fact of the space whose due time has come by the
/// time, and no other, and that a time past 2^63 is too large.
///
/// Facts of one space fall due at 1, 2 and 3, one never, and a fact of another space at 1. A
/// read of the first space by 2 finds the two due by 2, at its head; by 3, the three; by 0, none;
/// by 2^63 - 1, the three; by 2^63 it answers `too_large`; the other space by 2 finds its own; a
/// space with no entry finds none at the empty head.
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
            found_at(&store, &a, by(PAST - 1), &three, at(1, 1)).await?;
            let past = read(&store, &a, by(PAST)).await;
            let refused = past.map_err(|found| found.ends_with("answered `too_large`"));
            judge::equal("a read by due time by 2^63", &refused.err(), &Some(true))?;
            found_at(&store, &b, by(2), &[("e1", b"e1")], at(1, 1)).await?;
            found_at(&store, &space("c"), by(2), &[], EMPTY).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}
