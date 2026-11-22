// SPDX-License-Identifier: Apache-2.0
//! The clauses of the anchor, which every anchor holds, in memory, as a file or as an object: what
//! a new one holds, that it answers and keeps what the port's rule gives, that what it holds reads
//! back whole on another handle, and that a number past what a store's integer holds is refused
//! whole (§1.1; §9, clause 4).
//!
//! A place of the factory holds a new anchor, and a handle opened on it is the anchor. The rule is
//! the port's own, [`Anchored::advanced`] and [`Anchored::recorded`]: a clause takes what is due
//! from it, and never states it again. Two writers on one anchor are each anchor's own to hold: an
//! anchor in memory has one, and a file orders them by its lock.
//!
//! | Module | Its part |
//! |---|---|
//! | `calls` | the calls a clause makes, in their order, and what each is due to give |

mod calls;

use store::{Anchor, Anchored, Error};

use self::calls::{Call, edges, held_first, the_rule_s_cases, too_large};
use crate::factory::{again, answered, fresh};
use crate::{Broken, Factory, Ran, Run, judge};

/// Names each clause of the anchor, as its function is named.
///
/// # Examples
///
/// ```
/// use munus_store_suite::anchor::Clause;
///
/// assert_eq!(Clause::ALL.len(), 4);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// [`a_new_anchor_holds_era_zero_and_nothing_else`].
    ANewAnchorHoldsEraZeroAndNothingElse,
    /// [`what_an_anchor_answers_and_holds_is_what_the_rule_gives`].
    WhatAnAnchorAnswersAndHoldsIsWhatTheRuleGives,
    /// [`what_an_anchor_holds_reads_back_whole_on_another_handle`].
    WhatAnAnchorHoldsReadsBackWholeOnAnotherHandle,
    /// [`a_number_not_below_2_63_is_refused_whole_and_writes_nothing`].
    ANumberNotBelow263IsRefusedWholeAndWritesNothing,
}

impl Clause {
    /// Every member, in the order the clauses run.
    pub const ALL: &'static [Self] = &[
        Self::ANewAnchorHoldsEraZeroAndNothingElse,
        Self::WhatAnAnchorAnswersAndHoldsIsWhatTheRuleGives,
        Self::WhatAnAnchorHoldsReadsBackWholeOnAnotherHandle,
        Self::ANumberNotBelow263IsRefusedWholeAndWritesNothing,
    ];

    /// Returns the clause's name, which is its function's.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ANewAnchorHoldsEraZeroAndNothingElse => {
                "a_new_anchor_holds_era_zero_and_nothing_else"
            }
            Self::WhatAnAnchorAnswersAndHoldsIsWhatTheRuleGives => {
                "what_an_anchor_answers_and_holds_is_what_the_rule_gives"
            }
            Self::WhatAnAnchorHoldsReadsBackWholeOnAnotherHandle => {
                "what_an_anchor_holds_reads_back_whole_on_another_handle"
            }
            Self::ANumberNotBelow263IsRefusedWholeAndWritesNothing => {
                "a_number_not_below_2_63_is_refused_whole_and_writes_nothing"
            }
        }
    }

    /// Returns the sentence the clause holds.
    #[must_use]
    pub const fn holds(self) -> &'static str {
        match self {
            Self::ANewAnchorHoldsEraZeroAndNothingElse => {
                "a new anchor holds era 0 and nothing else"
            }
            Self::WhatAnAnchorAnswersAndHoldsIsWhatTheRuleGives => {
                "an anchor answers each advance and each record as the port's rule gives from what \
                 it held, and then holds the answer, or after a refusal what it held"
            }
            Self::WhatAnAnchorHoldsReadsBackWholeOnAnotherHandle => {
                "what an anchor holds reads back whole on a handle opened after the one that wrote \
                 it is dropped, every kind of value at its edges"
            }
            Self::ANumberNotBelow263IsRefusedWholeAndWritesNothing => {
                "an advance or a record that names a number not below 2^63 is refused as too large \
                 and writes nothing, whatever else it names"
            }
        }
    }

    // jscpd:ignore-start: every group judges a clause and runs it by its member in the same words
    /// Returns how the clause went, from what its body found.
    fn judged(self, found: Result<Ran, String>) -> Result<Ran, Broken> {
        crate::ran::judged(self.name(), self.holds(), found)
    }
}

/// Runs one clause of the anchor on the anchors the factory makes.
///
/// # Errors
///
/// [`Broken`] when the anchor does not hold the clause.
// jscpd:ignore-end
pub async fn run<F: Factory>(clause: Clause, factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Anchor,
{
    match clause {
        Clause::ANewAnchorHoldsEraZeroAndNothingElse => {
            a_new_anchor_holds_era_zero_and_nothing_else(factory).await
        }
        Clause::WhatAnAnchorAnswersAndHoldsIsWhatTheRuleGives => {
            what_an_anchor_answers_and_holds_is_what_the_rule_gives(factory).await
        }
        Clause::WhatAnAnchorHoldsReadsBackWholeOnAnotherHandle => {
            what_an_anchor_holds_reads_back_whole_on_another_handle(factory).await
        }
        Clause::ANumberNotBelow263IsRefusedWholeAndWritesNothing => {
            a_number_not_below_2_63_is_refused_whole_and_writes_nothing(factory).await
        }
    }
}

/// Runs every clause of the anchor, in the order of [`Clause::ALL`], on the anchors the factory
/// makes.
pub async fn every<F: Factory>(factory: &F) -> Run
where
    F::Opened: Anchor,
{
    let mut ran = Run::default();
    for clause in Clause::ALL {
        ran.push(clause.name(), run(*clause, factory).await);
    }
    ran
}

/// Returns what an anchor holds, or what it answered in place of it.
async fn read<A: Anchor>(anchor: &A) -> Result<Anchored, String> {
    answered("read", anchor.read().await)
}

/// Makes a call of an anchor, and returns what it answered.
async fn called<A: Anchor>(anchor: &A, call: &Call) -> Result<Anchored, Error> {
    match call {
        Call::Advance(to) => anchor.advance(to.clone()).await,
        Call::Record(checkpoint) => anchor.record(checkpoint.clone()).await,
    }
}

/// Makes a call of an anchor and holds that it answered what was due, and that the anchor then
/// holds the answer, or after a refusal what it held before.
async fn made<A: Anchor>(
    anchor: &A,
    n: usize,
    call: &Call,
    due: &Result<Anchored, Error>,
) -> Result<(), String> {
    let before = read(anchor).await?;
    let answer = called(anchor, call).await;
    judge::equal(&format!("the answer to call {n}, {call:?}"), &answer, due)?;
    let after = read(anchor).await?;
    let holds = due.as_ref().map_or(&before, |due| due);
    judge::equal(
        &format!("what the anchor holds after call {n}"),
        &after,
        holds,
    )
}

/// Holds that a new anchor holds era 0 and nothing else: no generation, no checkpoint, no count
/// and no highest revision issued, as [`Anchored::default`] says.
///
/// # Errors
///
/// [`Broken`] when the anchor does not hold it.
pub async fn a_new_anchor_holds_era_zero_and_nothing_else<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Anchor,
{
    let clause = Clause::ANewAnchorHoldsEraZeroAndNothingElse;
    clause.judged(
        async {
            let (_place, anchor) = fresh(factory).await?;
            let held = read(&anchor).await?;
            judge::equal("what a new anchor holds", &held, &Anchored::default())?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that an anchor answers each advance and each record as the port's rule gives from what it
/// held, and then holds the answer, or after a refusal what it held (§9, clause 4).
///
/// One new anchor is given, in order, the cases of the rule: the first checkpoint at 0; values
/// moved forward beside what an advance leaves alone; an era, a generation, a count and a highest
/// revision issued each moved back and each left where it is, a space and a count it does not hold
/// at 0 among them; an advance with one value behind among values forward; each kind named twice in
/// one advance, at one value and ascending; an advance that names nothing; and checkpoints behind,
/// equal and forward. Before each call the anchor is read, and what is due is the rule's on that.
///
/// # Errors
///
/// [`Broken`] when the anchor does not hold it.
pub async fn what_an_anchor_answers_and_holds_is_what_the_rule_gives<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Anchor,
{
    let clause = Clause::WhatAnAnchorAnswersAndHoldsIsWhatTheRuleGives;
    clause.judged(
        async {
            let (_place, anchor) = fresh(factory).await?;
            for (n, call) in the_rule_s_cases().iter().enumerate() {
                let due = call.due(&read(&anchor).await?);
                made(&anchor, n, call, &due).await?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that what an anchor holds reads back whole on a handle opened after the one that wrote it
/// is dropped, every kind of value at its edges.
///
/// One handle advances a new anchor to an era and values of each kind at 2^63 − 1 and at 1, under a
/// space and a kind of no character and under a name with a line feed and a letter outside ASCII,
/// and records a first checkpoint of no bytes; it is dropped, and a second handle must read what
/// the first was answered. The second records a checkpoint at 2^63 − 1 of every byte value, is
/// dropped, and a third must read what the second was answered.
///
/// # Errors
///
/// [`Broken`] when the anchor does not hold it.
pub async fn what_an_anchor_holds_reads_back_whole_on_another_handle<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Anchor,
{
    let clause = Clause::WhatAnAnchorHoldsReadsBackWholeOnAnotherHandle;
    clause.judged(
        async {
            let (place, first) = fresh(factory).await?;
            let (advance, empty, full) = edges();
            answered("advance", first.advance(advance).await)?;
            let written = answered("record", first.record(empty).await)?;
            drop(first);
            let second = again(factory, &place).await?;
            judge::equal(
                "what a second handle reads",
                &read(&second).await?,
                &written,
            )?;
            let written = answered("record", second.record(full).await)?;
            drop(second);
            let third = again(factory, &place).await?;
            judge::equal("what a third handle reads", &read(&third).await?, &written)?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that an advance or a record that names a number not below 2^63 is refused as too large
/// and writes nothing, whatever else it names.
///
/// A new anchor is advanced to era 3, with space `a` at generation 2, its count of tasks at 7 and
/// its highest revision issued at 9, and records checkpoint 5. Then each of these is refused as too
/// large, and the anchor then holds what it held: an era, a generation, a count and a highest
/// revision issued each at 2^63; a count at the greatest number of 64 bits; an advance whose era
/// moves forward and whose highest revision issued is at 2^63; one whose era is behind and whose
/// count is at 2^63; and a checkpoint numbered 2^63.
///
/// # Errors
///
/// [`Broken`] when the anchor does not hold it.
pub async fn a_number_not_below_2_63_is_refused_whole_and_writes_nothing<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Anchor,
{
    let clause = Clause::ANumberNotBelow263IsRefusedWholeAndWritesNothing;
    clause.judged(
        async {
            let (_place, anchor) = fresh(factory).await?;
            let (first, checkpoint) = held_first();
            answered("advance", anchor.advance(first).await)?;
            answered("record", anchor.record(checkpoint).await)?;
            for (n, call) in too_large().iter().enumerate() {
                made(&anchor, n, call, &Err(Error::TooLarge)).await?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}
