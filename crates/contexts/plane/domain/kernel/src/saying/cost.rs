// SPDX-License-Identifier: Apache-2.0
//! A cost's record (§1.5): a `witness` of what was spent on a task, by a party that held custody
//! of it or one the meter names. Who records it, and of what amount, are the ledger's checks
//! (`ledger::meter`); what it moves up the tree of tasks is `ledger::budget::cost`, on the chain
//! that starts at the nearest budget at or above its task.

use alloc::vec;
use alloc::vec::Vec;

use crate::ledger::meter::By;
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Amount, Id, Meter, Name};

/// A cost recorded against a task, on one meter (§1.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cost {
    /// The task.
    pub task: Id,
    /// The meter.
    pub meter: Meter,
    /// The amount spent.
    pub amount: Amount,
}

/// Returns what a cost's entry states (§1.1, §1.5): that it is a cost, its amount, which of the
/// two recorded it, so that a line may read only a witness's, and its meter.
#[must_use]
pub fn declared(cost: &Cost, by: By) -> Declared {
    let by = match by {
        By::Custodian => "custodian",
        By::Witness => "witness",
    };
    let named = |name: &str| Name(name.into());
    Declared {
        said: vec![Said::Name(named("cost"))],
        fields: Vec::from([
            (named("amount"), Said::Number(cost.amount.0)),
            (named("by"), Said::Name(named(by))),
            (named("meter"), Said::Name(cost.meter.0.clone())),
        ]),
        budgets: Vec::new(),
    }
}
