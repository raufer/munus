// SPDX-License-Identifier: Apache-2.0
//! A measure over live facts as a store keeps it: each fact of the space under the keys the
//! kernel gives it (`ledger::keys::of`), and one group of a measure counted over those keys by the
//! kernel's own count, `ledger::measure::counted`, held to the window as every store holds it
//! (§1.4, §6.7). The driver states no predicate of its own: what a fact counts in, and since when,
//! is the kernel's to say, and the window is the kernel's `ledger::measure::within`.

use kernel::ledger::keys::{self, With};
use kernel::ledger::measure;
use kernel::rules::guards;
use kernel::saying::task;
use kernel::seats::read;
use kernel::seats::region::of;
use kernel::shape::ledger::{Fact, Grouped, Id, Keys, Measure, Time, Window};

use crate::kernel::Kernel;

/// Returns each fact of `space` with its id and the keys the kernel gives it, with what they need
/// of the state: a hold's role, by the role its region names, and a task's message.
pub fn keyed(space: &Kernel) -> impl Iterator<Item = (&Id, &Fact, Keys)> {
    let state = &space.state;
    state.facts.iter().map(move |(id, fact)| {
        let role = match fact {
            Fact::Hold(hold) => state.roles.get(of(read::held(hold).1).1),
            Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_) => None,
        };
        let message =
            task::of(fact).and_then(|found| super::facts::message(space, task::message(found)));
        (id, fact, keys::of(fact, &With { role, message }))
    })
}

/// Returns the window a read of `measure` is held to in `space`: the repeats guard's line, where
/// it stands, for `repeats`, and none for any other measure, every fact of which counts.
#[must_use]
pub fn window(space: &Kernel, measure: &Measure) -> Option<Window> {
    (*measure == guards::repeats())
        .then(|| space.start.repeats())
        .flatten()
        .map(Window::Rolling)
}

/// The count of one group of `measure` at `now`, as a store keeps it: the ids the space's facts
/// count once in the group by their keys, within the measure's [`window`], what the fact `besides`
/// counts left out. None for a count past what an `i64` holds.
#[must_use]
pub fn counted(
    space: &Kernel,
    measure: &Measure,
    group: &[Grouped],
    now: Time,
    besides: Option<&Id>,
) -> Option<i64> {
    let keyed: Vec<(&Id, Keys)> = keyed(space).map(|(id, _, keys)| (id, keys)).collect();
    let found = measure::counted(
        keyed.iter().map(|(id, keys)| (*id, keys)),
        (measure, group),
        window(space, measure),
        now,
        besides,
    );
    i64::try_from(found).ok()
}
