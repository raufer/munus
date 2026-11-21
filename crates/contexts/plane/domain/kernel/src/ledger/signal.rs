// SPDX-License-Identifier: Apache-2.0
//! Signals (§1.3): what a runtime tells the plane, kept as its last value for what it names,
//! beside the ledger. A signal takes no revision and is in no entry (§9, clause 7).
//!
//! What each signal moves besides its last value, a pull's turn, a cursor's two positions, a
//! heartbeat's renewal of a lease, is its own section's, which adds it when it builds the signal.
//! When a signal makes a condition true, the reaction that follows is an entry like any other,
//! made by a verdict.

use crate::ledger::state::State;
use crate::shape::ledger::{Id, Signal, Time};

/// The last value of a signal, for what it names: when it came, and when what it names next
/// falls due, as the section that decides the signal says (§1.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Kept {
    /// When it came.
    pub at: Time,
    /// When what it names next falls due, or none.
    pub due: Option<Time>,
}

/// A signal as it is kept: which signal, what it names, and its value (§1.3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Signalled {
    /// The signal.
    pub signal: Signal,
    /// What it names: a registration, a task or a set.
    pub about: Id,
    /// Its value.
    pub kept: Kept,
}

/// Returns `state` with `signalled` kept as the last value of its signal for what it names, in
/// place of the one before; the ledger, the facts, the budgets, the measures and the heads are
/// left as they are, so a signal moves no revision (§1.3, §9, clause 7).
#[must_use]
pub fn kept(mut state: State, signalled: &Signalled) -> State {
    state
        .signals
        .insert((signalled.signal, signalled.about.clone()), signalled.kept);
    state
}
