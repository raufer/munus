// SPDX-License-Identifier: Apache-2.0
//! When a live hold next falls due by the clock (§3.2): its lease's silence from when it was last
//! renewed, its term from its take, the earlier of the two.

use munus_kernel::seats::read::due;
use munus_kernel::shape::ledger::Time;
use munus_kernel::shape::seats::{Breaks, Lease, Role};

use crate::talk::{agent, registration, seat};

/// Returns the agent's role with the lease `lease` and the term `term`, in seconds.
fn role(lease: Option<(u64, Breaks)>, term: Option<u64>) -> Role {
    Role {
        lease: lease.map(|(silence, breaks)| Lease {
            silence: Time(silence),
            breaks,
        }),
        term: term.map(Time),
        ..agent()
    }
}

/// A hold falls due at the earlier of its lease's silence from its last renewal and its term
/// from its take, and never where its role states neither.
///
/// Scenario: ana's registration of `agent/ana`, taken at 10 and last renewed at 40, under a
/// role that states a table of leases and terms: none; a lease of 30 broken by work; the same
/// lease and a term of 50; a term of 50 alone; a lease of 30 broken by presence (§3.2). What
/// varies is the role.
///
/// Expected behavior:
/// - with neither, it never falls due;
/// - a lease falls due 30 after the renewal, at 70, by work or by presence;
/// - with a term of 50 beside it, at 60, the term's end being the earlier;
/// - a term alone falls due 50 after the take, at 60.
#[test]
fn a_hold_falls_due_at_the_earlier_of_its_lease_and_its_term() {
    let mut live = registration("ana", &seat("agent", "ana"), 1);
    live.began = Time(10);
    live.renewed = Time(40);
    let cases = [
        (role(None, None), None),
        (role(Some((30, Breaks::Work)), None), Some(Time(70))),
        (role(Some((30, Breaks::Work)), Some(50)), Some(Time(60))),
        (role(None, Some(50)), Some(Time(60))),
        (role(Some((30, Breaks::Presence)), None), Some(Time(70))),
    ];
    for (role, expected) in cases {
        assert_eq!(due(&role, &live), expected, "{role:?}");
    }
}
