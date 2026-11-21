// SPDX-License-Identifier: Apache-2.0
//! The state of a space, folded from its verdicts: the ledger, each fact at its last value, the
//! roles declared, and what each seat's head has been served.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::saying::task;
use crate::shape::ask::Verdict;
use crate::shape::ledger::{Entry, Fact, Id, Name};
use crate::shape::seats::{Hold, Role, Seat};
use crate::shape::turn::Served;

/// A space's state, as the fold of the verdicts committed into it from its start (§1.1, §1.2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The ledger: every entry, in the order of its revision.
    pub entries: Vec<Entry>,
    /// Each fact that has an id, at its last value.
    pub facts: BTreeMap<Id, Fact>,
    /// Each role declared, by its name.
    pub roles: BTreeMap<Name, Role>,
    /// What each seat's head has been served, in order.
    pub heads: BTreeMap<Seat, Vec<Served>>,
}

/// Returns `state` with `verdict` applied: what fell due on the way and the act's entry, where
/// it was not refused, appended; each fact the verdict carries put at its new value; and what it
/// serves appended to each head. A refused act leaves only what fell due on its way (§1.1).
#[must_use]
pub fn apply(mut state: State, verdict: &Verdict) -> State {
    state.entries.extend(verdict.due.iter().cloned());
    match &verdict.act {
        Ok(entry) => state.entries.push(entry.clone()),
        Err(_) => return state,
    }
    for fact in &verdict.facts {
        match fact {
            Fact::Role(role) => {
                state.roles.insert(role.name.clone(), role.clone());
            }
            Fact::Hold(hold) => {
                state.facts.insert(held(hold).clone(), fact.clone());
            }
            Fact::Message(message) => {
                state.facts.insert(message.id.clone(), fact.clone());
            }
            Fact::Task(task) => {
                state.facts.insert(task::id(task).clone(), fact.clone());
            }
        }
    }
    for served in &verdict.heads {
        state
            .heads
            .entry(served.seat.clone())
            .or_default()
            .push(served.clone());
    }
    state
}

/// Returns a hold's id.
const fn held(hold: &Hold) -> &Id {
    match hold {
        Hold::Live(live) => &live.id,
        Hold::Ended(ended) => &ended.id,
    }
}
