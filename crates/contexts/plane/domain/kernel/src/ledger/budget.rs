// SPDX-License-Identifier: Apache-2.0
//! Budgets (§1.5): what a draw, a pass, a cost and an ending move up the tree of tasks, on one
//! meter, and the overruns recorded in that step.
//!
//! A budget's numbers are derived, and no measure: what is allotted and used under it is folded
//! up the tree of tasks, and each step that moves them gives the decider their new values, which
//! the verdict carries. A change at one budget reaches the budget it was drawn on only once its
//! carrier has ended, so the budgets a change moves are a chain: the one it lands on, then each
//! above it that [`reaches`] names, up to the first whose carrier is open. A decider reads that
//! chain and passes it here; nothing here asks, takes a clock or fails but a draw. [`tree`]
//! computes the same numbers from scratch, which is the law that the numbers kept must equal.

pub mod tree;

use alloc::vec::Vec;

use crate::shape::ledger::{Amount, Budget, Carried, Id};

/// Why a draw is refused, by the code of §8.1's table (§1.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Refused {
    /// `overrun`: the budget it would draw on was passed, and gives nothing more on that meter,
    /// an amount of 0 included.
    Overrun,
    /// `over_budget`: the sum is more than is left, which the refusal says.
    OverBudget {
        /// What is left of the budget it would draw on.
        left: Amount,
    },
}

impl Refused {
    /// Returns the code a refusal carries (§8.1).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Overrun => "overrun",
            Self::OverBudget { left: _ } => "over_budget",
        }
    }
}

/// The budgets a step moved, in the order of the chain it was given, with those at which it
/// records an overrun, the earliest given first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    /// Each budget the step moved, at its new numbers.
    pub budgets: Vec<Carried>,
    /// Each budget at which the step records an overrun, the earliest given first: the plane's
    /// entry for each follows the step's own.
    pub overruns: Vec<Carried>,
}

/// Returns what is left of a budget: the budget, less what is allotted and what is used.
#[must_use]
pub const fn left(carried: &Carried) -> Amount {
    Amount(
        carried
            .budget
            .amount
            .0
            .saturating_sub(carried.allotted.0)
            .saturating_sub(carried.used.0),
    )
}

/// Returns whether a budget is passed: what is used under it, with what is allotted under it, is
/// more than the budget; reaching it is not passing it (§1.5, §6.2).
#[must_use]
pub const fn passed(carried: &Carried) -> bool {
    carried.used.0.saturating_add(carried.allotted.0) > carried.budget.amount.0
}

/// Returns the budget a change at `carried` reaches next: the one it was drawn on, once its
/// carrier has ended; none while its carrier is open, or where nothing above carried one.
#[must_use]
pub const fn reaches(carried: &Carried) -> Option<&Id> {
    if carried.open {
        None
    } else {
        carried.budget.drawn_on.as_ref()
    }
}

/// Returns a budget as `carrier` carries it from the step that gives it: open, with nothing
/// allotted or used under it.
#[must_use]
pub const fn given(carrier: Id, budget: Budget) -> Carried {
    Carried {
        carrier,
        budget,
        open: true,
        allotted: Amount(0),
        used: Amount(0),
        overrun: false,
    }
}

/// Returns the budget a send draws `sum` from, on one meter, at its new numbers: what was drawn
/// is allotted under it from the step that admits the send. Where nothing above carries a budget
/// on that meter, nothing bounds the send there, and it draws on nothing.
///
/// # Errors
///
/// [`Refused::Overrun`] where an overrun was recorded at `above`, an amount of 0 included;
/// [`Refused::OverBudget`] where `sum` is more than is left there.
pub fn draw(above: Option<&Carried>, sum: Amount) -> Result<Option<Carried>, Refused> {
    let Some(above) = above else {
        return Ok(None);
    };
    if above.overrun {
        return Err(Refused::Overrun);
    }
    let left = left(above);
    if sum.0 > left.0 {
        return Err(Refused::OverBudget { left });
    }
    let mut drawn = above.clone();
    drawn.allotted = Amount(drawn.allotted.0.saturating_add(sum.0));
    Ok(Some(drawn))
}

/// Returns what a gated send's pass moves: the draw it held ends with nothing under it, and each
/// task it opens carries `each` of it, drawn where the draw was. The pass draws nothing and
/// reads no budget, an overrun recorded since included, so nothing above it moves.
#[must_use]
pub fn pass(held: Carried, tasks: &[Id], each: Amount) -> Vec<Carried> {
    let mut moved: Vec<Carried> = tasks
        .iter()
        .map(|task| {
            given(
                task.clone(),
                Budget {
                    meter: held.budget.meter.clone(),
                    amount: each,
                    drawn_on: held.budget.drawn_on.clone(),
                },
            )
        })
        .collect();
    moved.insert(
        0,
        Carried {
            open: false,
            allotted: Amount(0),
            used: Amount(0),
            ..held
        },
    );
    moved
}

/// Returns what a cost of `amount` moves, on the chain it reaches (§1.5): it counts against the
/// first, the nearest budget at or above its task, and reaches each above it through tasks that
/// have ended, in what is used under each.
#[must_use]
pub fn cost(chain: Vec<Carried>, amount: Amount) -> Moved {
    settled(
        chain
            .into_iter()
            .map(|mut carried| {
                carried.used = Amount(carried.used.0.saturating_add(amount.0));
                carried
            })
            .collect(),
    )
}

/// Returns what an ending moves, on the chain it reaches (§1.5): the first is the budget of the
/// task that ends, or of the gated send that ends without passing, whose draw is released;
/// above it, what it was given is no longer allotted, and in its place what is allotted and
/// used under it is.
#[must_use]
pub fn ended(chain: Vec<Carried>) -> Moved {
    let mut chain = chain.into_iter();
    let Some(mut first) = chain.next() else {
        return Moved::default();
    };
    first.open = false;
    let allotted = first.allotted.0.saturating_sub(first.budget.amount.0);
    let used = first.used.0;
    let mut moved = Vec::from([first]);
    moved.extend(chain.map(|mut carried| {
        carried.allotted = Amount(carried.allotted.0.saturating_add(allotted));
        carried.used = Amount(carried.used.0.saturating_add(used));
        carried
    }));
    settled(moved)
}

/// Returns `moved` with an overrun recorded at each budget it passes that had none: once for
/// each budget, when it is first passed, and never cleared (§1.5).
fn settled(moved: Vec<Carried>) -> Moved {
    let mut overruns = Vec::new();
    let budgets = moved
        .into_iter()
        .map(|mut carried| {
            if !carried.overrun && passed(&carried) {
                carried.overrun = true;
                overruns.insert(0, carried.clone());
            }
            carried
        })
        .collect();
    Moved { budgets, overruns }
}
