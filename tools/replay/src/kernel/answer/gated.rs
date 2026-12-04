// SPDX-License-Identifier: Apache-2.0
//! The kernel's questions about gated acts, answered from the driver's space: a gated act by its
//! id, the acts that wait at their gates, and the rules a step that states a gate is answered
//! with. What a waiting act counts in for the repeats guard is the kernel's to say
//! (`guards::counts_waiting`), and `counted` reads it by its keys.

use kernel::shape::act::{Act, Gated};
use kernel::shape::ask::{Answers, kind};
use kernel::shape::ledger::{Fact, Id};
use kernel::shape::rules::{Gate, Scope};

use crate::kernel::Kernel;

/// Returns the table a step starts with where it states `gate`: the rules that may match a send
/// already answered, the lines in force and one clause of the charter that gates the send so,
/// since the kit states what a rule decided (§5); an empty table where it states none.
#[must_use]
pub fn ruled(space: &Kernel, gate: Option<Gate>) -> Answers {
    let mut known = Answers::default();
    if let Some(gate) = gate {
        known.put::<kind::Rules>(
            (Scope::Space(space.start.space.clone()), Act::Send),
            space.start.gating(gate),
        );
    }
    known
}

/// Returns the gated act the plane made under `id`, where the state holds one.
#[must_use]
pub fn found(space: &Kernel, id: &Id) -> Option<Gated> {
    match space.state.facts.get(id) {
        Some(Fact::Gated(gated)) => Some(gated.clone()),
        Some(
            Fact::Role(_)
            | Fact::Hold(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Offer(_)
            | Fact::Set(_),
        )
        | None => None,
    }
}

#[cfg(test)]
mod tests;
