// SPDX-License-Identifier: Apache-2.0
//! The ledger's properties and laws, each a plain function over a state or a run, which says
//! what broke and where, and asks nothing of how the state was reached (§11, §1.4, §1.5, §9,
//! clause 7). A walk of the kernel calls them after each step.

use munus_kernel::ledger::State;
use munus_kernel::ledger::budget::tree;
use munus_kernel::ledger::measure::{Kind, Summary, folded};
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ledger::{Bookmark, Fact, Outcome};
use munus_kernel::shape::seats::Hold;

/// P8, order: the pair of the space's generation and the revision increases from each entry to
/// the next, the time never runs back, and no reaction is recorded before it was due.
pub fn p8(state: &State) -> Result<(), String> {
    for (earlier, later) in state.entries.iter().zip(state.entries.iter().skip(1)) {
        let place = |entry: &munus_kernel::shape::ledger::Entry| (entry.generation, entry.revision);
        if place(later) <= place(earlier) {
            return Err(format!(
                "P8: an entry at {:?} follows one at {:?}",
                place(later),
                place(earlier)
            ));
        }
        if later.time < earlier.time {
            return Err(format!(
                "P8: the time runs back from {:?} to {:?}",
                earlier.time, later.time
            ));
        }
    }
    for entry in &state.entries {
        if let Outcome::Applied { due } = entry.outcome
            && entry.time < due
        {
            return Err(format!(
                "P8: a reaction at {:?} is recorded before it was due at {due:?}",
                entry.time
            ));
        }
    }
    Ok(())
}

/// P10, the half the ledger owns: no live hold shows a token of a generation older than the
/// head's, so a restore has ended every hold made before it; and each token of one place is the
/// place of the take that fixed it, so that, with P8, no take fixes one that is not larger than
/// every one fixed before it.
pub fn p10(state: &State) -> Result<(), String> {
    let Some(head) = state.entries.last().map(|entry| Bookmark {
        generation: entry.generation,
        revision: entry.revision,
    }) else {
        return Ok(());
    };
    let mut fixed = Vec::new();
    for fact in state.facts.values() {
        let Fact::Hold(Hold::Live(live)) = fact else {
            continue;
        };
        if live.token.generation < head.generation {
            return Err(format!(
                "P10: the live hold {:?} shows a token of {:?}, older than the head's {:?}",
                live.id, live.token.generation, head.generation
            ));
        }
        if let Some(revision) = live.token.revision {
            fixed.push((live.token.generation, revision, &live.id));
        }
    }
    let takes: Vec<_> = state
        .entries
        .iter()
        .filter(|entry| entry.act == Act::Take)
        .map(|entry| (entry.generation, entry.revision))
        .collect();
    for (generation, revision, id) in &fixed {
        if !takes.contains(&(*generation, *revision)) {
            return Err(format!(
                "P10: the token of {id:?} is the place of no take in the ledger"
            ));
        }
    }
    Ok(())
}

/// P19, its second sentence: wherever what is used under a budget, with what is allotted under
/// it, is more than the budget, an overrun is recorded there. What is allotted and used is
/// computed from scratch from the tree of budgets and `costs`, and "more than" is said here; only
/// whether an overrun was recorded is read off the numbers kept.
pub fn p19(state: &State, costs: &[tree::Cost]) -> Result<(), String> {
    let all: Vec<_> = state.budgets.values().cloned().collect();
    for carried in &all {
        let (carrier, meter) = (&carried.carrier, &carried.budget.meter);
        let allotted = tree::allotted(&all, carrier, meter).0;
        let used = tree::used(&all, costs, carrier, meter).0;
        if used + allotted > carried.budget.amount.0 && !carried.overrun {
            return Err(format!(
                "P19: {carrier:?} on {meter:?} is passed, {used} used and {allotted} allotted under {}, \
                 with no overrun",
                carried.budget.amount.0
            ));
        }
    }
    Ok(())
}

/// The law of the tree (§1.5): the numbers kept for each budget are those computed from
/// scratch from the tree of budgets and the costs recorded, `costs`.
pub fn kept_is_the_tree(state: &State, costs: &[tree::Cost]) -> Result<(), String> {
    let all: Vec<_> = state.budgets.values().cloned().collect();
    for carried in &all {
        let (carrier, meter) = (&carried.carrier, &carried.budget.meter);
        let computed = (
            tree::allotted(&all, carrier, meter),
            tree::used(&all, costs, carrier, meter),
        );
        if (carried.allotted, carried.used) != computed {
            return Err(format!(
                "the tree: {carrier:?} on {meter:?} keeps {:?} allotted and {:?} used, and the tree \
                 gives {computed:?}",
                carried.allotted, carried.used
            ));
        }
    }
    Ok(())
}

/// Clause 7: a signal kept between `before` and `after` moved no revision: the ledger, the
/// facts, the roles, the heads, the budgets and the measures are as they were.
pub fn signal_moves_no_revision(before: &State, after: &State) -> Result<(), String> {
    let same = before.entries == after.entries
        && before.facts == after.facts
        && before.roles == after.roles
        && before.heads == after.heads
        && before.budgets == after.budgets
        && before.measures == after.measures;
    if same {
        Ok(())
    } else {
        Err("clause 7: a signal moved what only an entry moves".to_owned())
    }
}

/// Each measure's law (§1.4): the summary of two runs joined, the earlier first, is the two
/// runs' summaries combined, and the empty summary changes nothing on either side. The law is not
/// the whole of a measure: a depth combined to the shallower, or an age to the later start, keeps
/// it too, since the least and the greatest both join; what each reads is held apart.
pub fn joins(kind: Kind, earlier: &[Summary], later: &[Summary]) -> Result<(), String> {
    let whole: Vec<_> = earlier.iter().chain(later).cloned().collect();
    let joined = folded(kind, &whole);
    let (first, second) = (folded(kind, earlier), folded(kind, later));
    let combined = first
        .as_ref()
        .zip(second.as_ref())
        .and_then(|(first, second)| first.combine(second));
    if joined.is_none() || joined != combined {
        return Err(format!(
            "{kind:?}: the run joined is {joined:?}, and its parts combined are {combined:?}"
        ));
    }
    let empty = Summary::empty(kind);
    let unit = joined.as_ref().is_some_and(|run| {
        empty.combine(run).as_ref() == Some(run) && run.combine(&empty).as_ref() == Some(run)
    });
    if unit {
        Ok(())
    } else {
        Err(format!("{kind:?}: the empty summary changes {joined:?}"))
    }
}
