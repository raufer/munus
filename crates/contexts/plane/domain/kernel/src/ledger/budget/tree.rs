// SPDX-License-Identifier: Apache-2.0
//! A budget's numbers computed from scratch, as §1.5's sentences define them, from what each
//! budget was drawn on, whether its carrier is open, and the costs: the law that the numbers a
//! step keeps must equal at every step.
//!
//! "What is allotted under a budget is the sum, over everything drawn on it, of: the budget of a
//! task that is open; what a gated send holds while it waits; and, for a task that has ended,
//! what is allotted under it, by this same rule, at any depth. What is used under it is the sum
//! of the costs that count against it, and of what was used under each task drawn on it that has
//! ended." Only each budget's amount, what it was drawn on and whether its carrier is open are
//! read here, never the numbers kept.

use crate::shape::ledger::{Amount, Carried, Id, Meter};

/// A cost as it counts: against which budget, on which meter, and how much (§1.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cost {
    /// The carrier of the budget it counts against: the nearest at or above its task.
    pub counts_at: Id,
    /// Its meter.
    pub meter: Meter,
    /// Its amount.
    pub amount: Amount,
}

/// Returns what is allotted under the budget that `carrier` carries on `meter`, among `budgets`.
#[must_use]
pub fn allotted(budgets: &[Carried], carrier: &Id, meter: &Meter) -> Amount {
    drawn_on(budgets, carrier, meter).fold(Amount(0), |sum, child| {
        let part = if child.open {
            child.budget.amount
        } else {
            allotted(budgets, &child.carrier, meter)
        };
        Amount(sum.0.saturating_add(part.0))
    })
}

/// Returns what is used under the budget that `carrier` carries on `meter`, among `budgets`,
/// with `costs` recorded.
#[must_use]
pub fn used(budgets: &[Carried], costs: &[Cost], carrier: &Id, meter: &Meter) -> Amount {
    let own = costs
        .iter()
        .filter(|cost| cost.counts_at == *carrier && cost.meter == *meter)
        .fold(0_i64, |sum, cost| sum.saturating_add(cost.amount.0));
    let below = drawn_on(budgets, carrier, meter)
        .filter(|child| !child.open)
        .fold(0_i64, |sum, child| {
            sum.saturating_add(used(budgets, costs, &child.carrier, meter).0)
        });
    Amount(own.saturating_add(below))
}

/// Returns the budgets on `meter` drawn on the one that `carrier` carries.
fn drawn_on<'a>(
    budgets: &'a [Carried],
    carrier: &'a Id,
    meter: &'a Meter,
) -> impl Iterator<Item = &'a Carried> {
    budgets.iter().filter(move |child| {
        child.budget.meter == *meter && child.budget.drawn_on.as_ref() == Some(carrier)
    })
}
