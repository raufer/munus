// SPDX-License-Identifier: Apache-2.0
//! The clauses of what a step carries beside its entries and facts, and the reads that give it
//! back: what it serves to each seat's head (§4.6), the work under a hold it is (§3.2), and the
//! holds begun at a region, which a hold's generation counts (§3.3, rule 3; §9, clause 3); the
//! several entries one act's step holds under its author and id (§9, clause 3); and the content
//! each entry carries, kept apart from it (§1.2).
//!
//! They are a group of their own, run by [`every`] and called by name, so that a store that has
//! not built these yet is not run on them by its call of the step's group.
//!
//! | Module | Its clauses |
//! |---|---|
//! | `served` | what a step serves, in order at each seat, and nothing of a step refused |
//! | `worked` | the work under a hold, its time and the hold's due time it moves |
//! | `begun` | the facts ever keyed at a region, each once, a region apart from a region inside it |
//! | `bound` | a number past what a store's integer holds, in a step's work and in a region read |
//! | `across` | what steps carried, across an export and an import, and across a restore |
//! | `acts` | one act's several entries under its author and id, in one step and in no later one |
//! | `content` | the content kept with an entry, by its place, in its space and generation alone |

mod across;
mod acts;
mod begun;
mod bound;
mod content;
mod served;
mod worked;

pub use across::{
    a_restore_keeps_what_steps_carried_up_to_its_backup,
    an_export_and_an_import_keep_what_steps_carried,
};
pub use acts::one_act_s_entries_under_its_author_and_id_land_in_one_step_and_in_no_later_one;
pub use begun::the_facts_ever_keyed_at_a_region_are_counted_each_once;
pub use bound::a_number_past_a_store_s_integer_in_what_a_step_carries_is_refused_whole;
pub use content::the_content_kept_with_an_entry_reads_back_by_its_place;
pub use served::what_a_step_serves_reads_back_in_order_at_each_seat;
pub use worked::the_work_under_a_hold_reads_back_and_moves_the_hold_s_due_time;

use kernel::shape::ledger::{Id, Space, Time};
use kernel::shape::seats::{Region, Seat, Worked};
use kernel::shape::turn::{Item, Served};
use store::{Begun, Beside, Ledger, Operator, SeatHead, Work};

use crate::factory::answered;
use crate::{Broken, Factory, Ran, Run};

/// Names each clause of what a step carries, as its function is named.
///
/// # Examples
///
/// ```
/// use munus_store_suite::ledger::carried::Clause;
///
/// assert_eq!(
///     Clause::WhatAStepServesReadsBackInOrderAtEachSeat.name(),
///     "what_a_step_serves_reads_back_in_order_at_each_seat"
/// );
/// assert_eq!(Clause::ALL.len(), 8);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// [`what_a_step_serves_reads_back_in_order_at_each_seat`].
    WhatAStepServesReadsBackInOrderAtEachSeat,
    /// [`the_work_under_a_hold_reads_back_and_moves_the_hold_s_due_time`].
    TheWorkUnderAHoldReadsBackAndMovesTheHoldSDueTime,
    /// [`the_facts_ever_keyed_at_a_region_are_counted_each_once`].
    TheFactsEverKeyedAtARegionAreCountedEachOnce,
    /// [`a_number_past_a_store_s_integer_in_what_a_step_carries_is_refused_whole`].
    ANumberPastAStoreSIntegerInWhatAStepCarriesIsRefusedWhole,
    /// [`an_export_and_an_import_keep_what_steps_carried`].
    AnExportAndAnImportKeepWhatStepsCarried,
    /// [`a_restore_keeps_what_steps_carried_up_to_its_backup`].
    ARestoreKeepsWhatStepsCarriedUpToItsBackup,
    /// [`one_act_s_entries_under_its_author_and_id_land_in_one_step_and_in_no_later_one`].
    OneActSEntriesUnderItsAuthorAndIdLandInOneStepAndInNoLaterOne,
    /// [`the_content_kept_with_an_entry_reads_back_by_its_place`].
    TheContentKeptWithAnEntryReadsBackByItsPlace,
}

impl Clause {
    /// Every member, in the order the clauses run.
    pub const ALL: &'static [Self] = &[
        Self::WhatAStepServesReadsBackInOrderAtEachSeat,
        Self::TheWorkUnderAHoldReadsBackAndMovesTheHoldSDueTime,
        Self::TheFactsEverKeyedAtARegionAreCountedEachOnce,
        Self::ANumberPastAStoreSIntegerInWhatAStepCarriesIsRefusedWhole,
        Self::AnExportAndAnImportKeepWhatStepsCarried,
        Self::ARestoreKeepsWhatStepsCarriedUpToItsBackup,
        Self::OneActSEntriesUnderItsAuthorAndIdLandInOneStepAndInNoLaterOne,
        Self::TheContentKeptWithAnEntryReadsBackByItsPlace,
    ];

    /// Returns the clause's name, which is its function's.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::WhatAStepServesReadsBackInOrderAtEachSeat => {
                "what_a_step_serves_reads_back_in_order_at_each_seat"
            }
            Self::TheWorkUnderAHoldReadsBackAndMovesTheHoldSDueTime => {
                "the_work_under_a_hold_reads_back_and_moves_the_hold_s_due_time"
            }
            Self::TheFactsEverKeyedAtARegionAreCountedEachOnce => {
                "the_facts_ever_keyed_at_a_region_are_counted_each_once"
            }
            Self::ANumberPastAStoreSIntegerInWhatAStepCarriesIsRefusedWhole => {
                "a_number_past_a_store_s_integer_in_what_a_step_carries_is_refused_whole"
            }
            Self::AnExportAndAnImportKeepWhatStepsCarried => {
                "an_export_and_an_import_keep_what_steps_carried"
            }
            Self::ARestoreKeepsWhatStepsCarriedUpToItsBackup => {
                "a_restore_keeps_what_steps_carried_up_to_its_backup"
            }
            Self::OneActSEntriesUnderItsAuthorAndIdLandInOneStepAndInNoLaterOne => {
                "one_act_s_entries_under_its_author_and_id_land_in_one_step_and_in_no_later_one"
            }
            Self::TheContentKeptWithAnEntryReadsBackByItsPlace => {
                "the_content_kept_with_an_entry_reads_back_by_its_place"
            }
        }
    }

    /// Returns the sentence the clause holds.
    #[must_use]
    pub const fn holds(self) -> &'static str {
        match self {
            Self::WhatAStepServesReadsBackInOrderAtEachSeat => {
                "what the steps of a space serve to a seat's head reads back, every item in the \
                 order served, at the head read, and a refused step serves nothing (§4.6)"
            }
            Self::TheWorkUnderAHoldReadsBackAndMovesTheHoldSDueTime => {
                "the last work under a hold reads back, its step moves the hold's due time to the \
                 work's and is the hold's last move, and a refused step keeps no work (§3.2)"
            }
            Self::TheFactsEverKeyedAtARegionAreCountedEachOnce => {
                "the facts ever keyed at exactly a region are counted each once, whatever they are \
                 keyed by later, and a region inside another counts apart (§3.3, rule 3)"
            }
            Self::ANumberPastAStoreSIntegerInWhatAStepCarriesIsRefusedWhole => {
                "a step whose work names a time not below 2^63 is refused whole as `too_large`, \
                 before a moved head, and keeps nothing, and so is a read by an interval past it"
            }
            Self::AnExportAndAnImportKeepWhatStepsCarried => {
                "what steps served, the work under each hold and the holds begun at each region \
                 read back alike after an export and an import"
            }
            Self::ARestoreKeepsWhatStepsCarriedUpToItsBackup => {
                "a restore puts back what steps served, the work under each hold and the holds \
                 begun at each region as the backup held them, and nothing after it"
            }
            Self::OneActSEntriesUnderItsAuthorAndIdLandInOneStepAndInNoLaterOne => {
                "the entries one step holds under one author and id land as one act's, read back \
                 by the id in their order, and no later step adds to them (§9, clause 3; P7, §11)"
            }
            Self::TheContentKeptWithAnEntryReadsBackByItsPlace => {
                "the content kept apart with an entry reads back by its place, byte for byte, at \
                 the head read; a place that holds no entry, or one of another generation, reads \
                 none, in each space apart; and a place past 2^63 is refused as `too_large` (§1.2)"
            }
        }
    }

    // jscpd:ignore-start: each group's sum of clauses judges its clause and runs it by its member in one form, as `beside` and `ledger` do
    /// Returns how the clause went, from what its body found.
    fn judged(self, found: Result<Ran, String>) -> Result<Ran, Broken> {
        crate::ran::judged(self.name(), self.holds(), found)
    }
}

/// Runs one clause of what a step carries on the stores the factory makes.
///
/// # Errors
///
/// [`Broken`] when the store does not hold the clause.
pub async fn run<F: Factory>(clause: Clause, factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside + Operator,
{
    // jscpd:ignore-end
    match clause {
        Clause::WhatAStepServesReadsBackInOrderAtEachSeat => {
            what_a_step_serves_reads_back_in_order_at_each_seat(factory).await
        }
        Clause::TheWorkUnderAHoldReadsBackAndMovesTheHoldSDueTime => {
            the_work_under_a_hold_reads_back_and_moves_the_hold_s_due_time(factory).await
        }
        Clause::TheFactsEverKeyedAtARegionAreCountedEachOnce => {
            the_facts_ever_keyed_at_a_region_are_counted_each_once(factory).await
        }
        Clause::ANumberPastAStoreSIntegerInWhatAStepCarriesIsRefusedWhole => {
            a_number_past_a_store_s_integer_in_what_a_step_carries_is_refused_whole(factory).await
        }
        Clause::AnExportAndAnImportKeepWhatStepsCarried => {
            an_export_and_an_import_keep_what_steps_carried(factory).await
        }
        Clause::ARestoreKeepsWhatStepsCarriedUpToItsBackup => {
            a_restore_keeps_what_steps_carried_up_to_its_backup(factory).await
        }
        Clause::OneActSEntriesUnderItsAuthorAndIdLandInOneStepAndInNoLaterOne => {
            one_act_s_entries_under_its_author_and_id_land_in_one_step_and_in_no_later_one(factory)
                .await
        }
        Clause::TheContentKeptWithAnEntryReadsBackByItsPlace => {
            the_content_kept_with_an_entry_reads_back_by_its_place(factory).await
        }
    }
}

/// Runs every clause of what a step carries, in the order of [`Clause::ALL`], on the stores the
/// factory makes.
pub async fn every<F: Factory>(factory: &F) -> Run
where
    F::Opened: Ledger + Beside + Operator,
{
    let mut ran = Run::default();
    for clause in Clause::ALL {
        ran.push(clause.name(), run(*clause, factory).await);
    }
    ran
}

/// Returns the seat of an agent at a point, in the space given.
fn seat_in(space: &Space, point: &str) -> Seat {
    Seat {
        space: space.clone(),
        role: kernel::shape::ledger::Name("agent".to_owned()),
        point: kernel::shape::ledger::Name(point.to_owned()),
    }
}

/// Returns an item served to a seat's head: its word and the fact.
fn served(seat: &Seat, word: Item, fact: &str) -> Served {
    Served {
        seat: seat.clone(),
        word,
        fact: Id(fact.to_owned()),
    }
}

/// Returns work under a hold that came at `at`, with the hold's next due time.
fn work(hold: &str, at: u64, due: Option<u64>) -> Worked {
    Worked {
        hold: Id(hold.to_owned()),
        at: Time(at),
        due: due.map(Time),
    }
}

/// Returns the region of exactly one seat.
fn one(seat: &Seat) -> Region {
    Region::Seat(seat.clone())
}

/// Returns what a seat's head was served, or what the store answered in place of it.
async fn given<L: Ledger>(store: &L, space: &Space, seat: &Seat) -> Result<SeatHead, String> {
    answered("served", store.served(space, seat).await)
}

/// Returns how many facts were ever keyed at a region, or what the store answered in place of it.
async fn counted<L: Ledger>(store: &L, space: &Space, region: &Region) -> Result<Begun, String> {
    answered("begun", store.begun(space, region).await)
}

/// Returns the last work under a hold, or what the store answered in place of it.
async fn worked_at<L: Ledger>(store: &L, space: &Space, hold: &str) -> Result<Work, String> {
    answered("worked", store.worked(space, &Id(hold.to_owned())).await)
}
