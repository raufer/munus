// SPDX-License-Identifier: Apache-2.0
//! Signals (§1.3, §9, clause 7) on the walk of the order: a signal moves no revision, and its
//! last value is the one kept.

use crate::ledger::order::{Move, Walk};
use crate::ledger::properties::signal_moves_no_revision;
use crate::ledger::seeded::Seeded;

/// A signal moves no revision, and the last value of each signal for what it names is the one
/// kept last.
///
/// Scenario: the walks of the order, 300 of 50 moves each, drawn from the seeds 0 to 299, in
/// which heartbeats and progress about the space's holds come between takes, refusals,
/// backups and restores (§1.3, §9, clause 7).
///
/// Expected behavior:
/// - at every signal, the ledger, the facts, the roles, the heads, the budgets and the measures
///   are what they were before it;
/// - at every signal, its value is the last kept for it and what it names;
/// - at least one signal is kept on the walks.
#[test]
fn a_signal_moves_no_revision_and_its_last_value_is_the_one_kept() {
    let mut signals = 0;
    for seed in 0..300 {
        let mut seeded = Seeded::new(seed);
        let mut walk = Walk::new();
        for step in 0..50 {
            let Move::Signal(before, signalled) = walk.step(&mut seeded) else {
                continue;
            };
            signals += 1;
            signal_moves_no_revision(&before, &walk.state)
                .unwrap_or_else(|broke| panic!("seed {seed}, move {step}: {broke}"));
            assert_eq!(
                walk.state
                    .signals
                    .get(&(signalled.signal, signalled.about.clone())),
                Some(&signalled.kept),
                "seed {seed}, move {step}"
            );
        }
    }
    assert!(signals > 0);
}
