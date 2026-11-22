// SPDX-License-Identifier: Apache-2.0
//! The properties of saying and owing that this section holds (§11): P2, P4 and P11, each a plain
//! function over a state, or over a state and the one before it, which states its terms itself
//! and asks no function of the kernel what they mean. A walk through the deciders calls them after
//! each step.

use munus_kernel::ledger::State;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Entry, Fact, Id};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::parties::Author;
use munus_kernel::shape::task::Task;

/// Returns each task the state holds, by its id, with whether it is open and the number of
/// custodians it has: one in hand or at work, none with the plane or closed.
fn tasks(state: &State) -> Vec<(&Id, &Task, bool, usize)> {
    state
        .facts
        .iter()
        .filter_map(|(id, fact)| match fact {
            Fact::Task(found) => Some((id, found)),
            Fact::Role(_) | Fact::Hold(_) | Fact::Message(_) | Fact::Gated(_) | Fact::Offer(_) => {
                None
            }
        })
        .map(|(id, found)| {
            let (open, custodians) = match found {
                Task::Gated(_) | Task::Waiting(_) => (true, 0),
                Task::Taken(_) | Task::Working(_) => (true, 1),
                Task::Closed(_) => (false, 0),
            };
            (id, found, open, custodians)
        })
        .collect()
}

/// Returns whether `entry` ends the task `id`: the plane's `end` of it, or the act that ends it
/// by its own entry, a refusal by the seat addressed or a cancel by the party it is owed to.
fn ends(entry: &Entry, id: &Id) -> bool {
    let names = entry.effects.iter().any(|effect| effect.fact == *id);
    let stated = |word: &str| {
        entry.declared.said
            == [Said::Name(munus_kernel::shape::ledger::Name(
                word.to_owned(),
            ))]
    };
    names
        && (matches!(entry.act, Act::Reaction(Reaction::End))
            || (entry.act == Act::Refuse && stated("refused"))
            || (entry.act == Act::Cancel && stated("canceled")))
}

/// P2, nothing is lost: every open task is with the plane or with one custodian, whose custody
/// came from a hold the state knows; every open task has no ending in the ledger, and every task
/// that is not open has exactly one.
pub fn p2(state: &State) -> Result<(), String> {
    for (id, found, open, custodians) in tasks(state) {
        if custodians > 1 {
            return Err(format!("P2: {} has {custodians} custodians", id.0));
        }
        let source = match found {
            Task::Taken(taken) => Some(&taken.custody.source),
            Task::Working(working) => Some(&working.custody.source),
            Task::Gated(_) | Task::Waiting(_) | Task::Closed(_) => None,
        };
        if let Some(source) = source
            && !matches!(state.facts.get(source), Some(Fact::Hold(_)))
        {
            return Err(format!(
                "P2: {} is held under {}, which is no hold",
                id.0, source.0
            ));
        }
        let endings = state.entries.iter().filter(|entry| ends(entry, id)).count();
        match (open, endings) {
            (true, 0) | (false, 1) => {}
            (true, _) => return Err(format!("P2: {} is open with {endings} endings", id.0)),
            (false, _) => return Err(format!("P2: {} is closed with {endings} endings", id.0)),
        }
    }
    Ok(())
}

/// P4, endings: from `before` to `after`, a task closed in `before` is the same in `after`, and
/// no task is ended twice in the ledger.
pub fn p4(before: &State, after: &State) -> Result<(), String> {
    for (id, found, open, _) in tasks(before) {
        if !open && after.facts.get(id) != Some(&Fact::Task(found.clone())) {
            return Err(format!("P4: {}, closed, changed", id.0));
        }
    }
    for (id, _, _, _) in tasks(after) {
        let endings = after.entries.iter().filter(|entry| ends(entry, id)).count();
        if endings > 1 {
            return Err(format!("P4: {} ended {endings} times", id.0));
        }
    }
    Ok(())
}

/// P11, no debt without an act: a task that is `working` has, in the ledger, an act of an agent
/// on it for the seat that takes it on: a report on work, which states nothing, or a take made in
/// the capacity of a seat that parties hold.
pub fn p11(state: &State) -> Result<(), String> {
    for (id, found, _, _) in tasks(state) {
        match found {
            Task::Working(_) => {}
            Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Closed(_) => continue,
        }
        let acted = state.entries.iter().any(|entry| {
            let by_agent = match &entry.author {
                Author::Principal {
                    principal: _,
                    seat: _,
                    capacity,
                    chain: _,
                } => Some(capacity.is_some()),
                Author::Owner(_) | Author::Plane(_) => None,
            };
            let report = entry.act == Act::Report && entry.declared.said.is_empty();
            let take = entry.act == Act::Take && by_agent == Some(true);
            entry.effects.iter().any(|effect| effect.fact == *id)
                && by_agent.is_some()
                && (report || take)
        });
        if !acted {
            return Err(format!(
                "P11: {} is working, and no agent acted on it",
                id.0
            ));
        }
    }
    Ok(())
}
