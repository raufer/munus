// SPDX-License-Identifier: Apache-2.0
//! A rule that gates an act (§5, §6.1, §6.2): an act waits because a rule says so, and the rule's
//! clause says what it waits for. A clause of the space's charter in force that gates on an
//! approval makes the act wait for one, by any one of the witnesses it names, in the order of their
//! names, or by the scope's owner where it names none.
//!
//! A clause that gates on an approval is no guard of the grammar, and `rules::guards::met` passes
//! over it; a cap's line, which makes a task wait at its address, is a guard's, and not read here.

use alloc::vec::Vec;

use crate::shape::act::Waits;
use crate::shape::ask::NotBuilt;
use crate::shape::parties::Principal;
use crate::shape::rules::{Clause, Effect, Gate, Layer, RolloutState};

/// Returns whether any clause among `clauses` gates the act it matches on an approval.
#[must_use]
pub fn gates(clauses: &[Clause]) -> bool {
    clauses.iter().any(|clause| approval(clause).is_some())
}

/// Returns the witnesses a clause gates on, where it gates the act on an approval.
fn approval(clause: &Clause) -> Option<&[Principal]> {
    match &clause.effect {
        Effect::Gate(Gate::Approval(witnesses)) => Some(witnesses.as_slice()),
        Effect::Gate(Gate::Cap) | Effect::Refuse => None,
    }
}

/// Returns what the clauses among `clauses` make the act they match wait for (§5): none where none
/// gates; an approval, by the witnesses one charter's clause in force names, in the order of their
/// names, where it gates.
///
/// # Errors
///
/// [`NotBuilt`] for a clause that gates in a rollout state other than `enforce`, for one of a layer
/// other than the charter, and where more than one clause gates, since an act that waits for each
/// of several gates is not built.
pub fn waits(clauses: &[Clause]) -> Result<Option<Waits>, NotBuilt> {
    let mut gated = None;
    for clause in clauses {
        let Some(witnesses) = approval(clause) else {
            continue;
        };
        match clause.rollout {
            RolloutState::Enforce => {}
            RolloutState::Off | RolloutState::Log | RolloutState::Warn | RolloutState::Freeze => {
                return Err(NotBuilt(
                    "a rule that gates a send, in a rollout state other than `enforce`",
                ));
            }
        }
        match clause.layer {
            Layer::Charter => {}
            Layer::Grammar | Layer::Conventions | Layer::Commitments => {
                return Err(NotBuilt(
                    "a rule that gates a send, of a layer other than the charter",
                ));
            }
        }
        if gated.is_some() {
            return Err(NotBuilt("a send that more than one rule gates"));
        }
        let mut named: Vec<_> = witnesses.to_vec();
        named.sort();
        gated = Some(Waits::Approval(named));
    }
    Ok(gated)
}
