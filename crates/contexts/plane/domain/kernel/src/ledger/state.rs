// SPDX-License-Identifier: Apache-2.0
//! The state of a space, folded from its verdicts and its signals: the ledger, each fact at its
//! last value, the roles declared, what each seat's head has been served, each budget's numbers,
//! what each measure over a window was appended, and each signal's last value.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::saying::task;
use crate::shape::ask::{Heard, Verdict};
use crate::shape::ledger::{
    Carried, Entry, Fact, Grouped, Id, Kept, Measure, Meter, Name, Signal, Time,
};
use crate::shape::seats::{Hold, Role, Seat};
use crate::shape::turn::Served;

/// One amount appended to a group of a measure over a window, at the time of its step.
pub type Row = (Time, i64);

/// A space's state, as the fold of the verdicts committed into it from its start, and of the
/// signals kept beside it (§1.1 to §1.5).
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
    /// Each budget, by what carries it and its meter, at its last numbers (§1.5).
    pub budgets: BTreeMap<(Id, Meter), Carried>,
    /// What each group of a measure over a window was appended, each amount at the time of its
    /// step, in order (§1.4).
    pub measures: BTreeMap<(Measure, Vec<Grouped>), Vec<Row>>,
    /// Each signal's last value, by the signal and what it names (§1.3).
    pub signals: BTreeMap<(Signal, Id), Kept>,
}

/// Returns `state` with `verdict` applied: what fell due on the way and the act's entry, where
/// it was not refused, appended; each fact the verdict carries put at its new value; each budget
/// put at its new numbers; what it adds to each measure over a window appended at the time of
/// its last entry; and what it serves appended to each head. Whatever a verdict carries is
/// applied: a refused act's verdict carries only what fell due on its way (§1.1), which its
/// decider holds to.
#[must_use]
pub fn apply(mut state: State, verdict: &Verdict) -> State {
    state.entries.extend(verdict.due.iter().cloned());
    if let Ok(entry) = &verdict.act {
        state.entries.push(entry.clone());
    }
    let stepped = verdict
        .due
        .iter()
        .chain(verdict.act.iter())
        .last()
        .map(|entry| entry.time);
    for fact in &verdict.facts {
        state = put(state, fact);
    }
    for carried in &verdict.budgets {
        state.budgets.insert(
            (carried.carrier.clone(), carried.budget.meter.clone()),
            carried.clone(),
        );
    }
    if let Some(at) = stepped {
        for appended in &verdict.measures {
            state
                .measures
                .entry((appended.measure.clone(), appended.group.clone()))
                .or_default()
                .push((at, appended.amount));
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

/// Returns `state` with what a signal's decider decided folded in, as a verdict is (§1.3, §9,
/// clause 7): the plane's entries that followed appended, each fact they move put at its new
/// value, what they serve appended to each head, and the signal's last value kept where the plane
/// kept one. A signal heard and kept nothing of, and a refused one, move nothing but what followed
/// on their way, which their decider holds to; the signal itself takes no revision.
#[must_use]
pub fn heard(mut state: State, heard: &Heard) -> State {
    state.entries.extend(heard.due.iter().cloned());
    for fact in &heard.facts {
        state = put(state, fact);
    }
    for served in &heard.heads {
        state
            .heads
            .entry(served.seat.clone())
            .or_default()
            .push(served.clone());
    }
    if let Ok(Some(signalled)) = &heard.kept {
        state.signals.insert(
            (signalled.signal(), signalled.about().clone()),
            signalled.kept(),
        );
    }
    state
}

/// Returns `state` with `fact` put at its value: a role by its name, any other fact by its id.
fn put(mut state: State, fact: &Fact) -> State {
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
    state
}

/// Returns a hold's id.
const fn held(hold: &Hold) -> &Id {
    match hold {
        Hold::Live(live) => &live.id,
        Hold::Ended(ended) => &ended.id,
    }
}
