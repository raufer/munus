// SPDX-License-Identifier: Apache-2.0
//! Work under a hold (§3.2): an act in the capacity of a binding is work under it, which starts
//! the silence of a lease that work breaks again; the kernel keeps no time of work yet, so such an
//! act stops as not built, and one under a binding whose lease is none or is broken by presence
//! is decided as before.

use munus_kernel::admit::Admit;
use munus_kernel::shape::ask::{NotBuilt, kind};
use munus_kernel::shape::ledger::{Id, Time};
use munus_kernel::shape::parties::{Author, Capacity};
use munus_kernel::shape::seats::{Breaks, Hold, Lease, Role};

use crate::bind::team;
use crate::parties::{lending, send_in};
use crate::talk::{converse, name, principal, registration, seat};

/// A send in the capacity of a binding whose lease work breaks stops as not built, and one whose
/// binding's role states no lease, or a lease that presence breaks, is admitted as before.
///
/// Scenario: ana, attending `agent/ana`, sends `x` to bo in the capacity of `hold-7`, the live
/// binding of `team/x` that `agent/ana` holds, where `team` states a lease of 100 that work
/// breaks; no lease; and a lease of no silence that presence breaks, ana's registration
/// attending the seat (§3.2, work under a hold; §8.1, step 4). What varies is `team`'s lease.
///
/// Expected behavior:
/// - under a lease that work breaks, the send stops as not built, naming work under a hold whose
///   lease work breaks;
/// - under no lease, and under a lease that presence breaks, its entry is admitted, by ana as
///   `agent/ana` in the capacity of `hold-7`.
#[test]
fn a_send_in_the_capacity_of_a_binding_whose_lease_work_breaks_stops_as_not_built() {
    let hold_7 = Capacity::Hold(Id("hold-7".to_owned()));
    let decided = |lease: Option<Lease>| {
        let mut world = lending();
        let role = Role {
            lease,
            keepalive: false,
            ..team(1)
        };
        world.put::<kind::Role>(name("team"), Some(role));
        world.put::<kind::Holders>(
            seat("agent", "ana"),
            vec![Hold::Live(registration("ana", &seat("agent", "ana"), 2))],
        );
        converse::<Admit>(&send_in(hold_7.clone()), &world).0
    };
    let lease = |silence: u64, breaks: Breaks| {
        Some(Lease {
            silence: Time(silence),
            breaks,
        })
    };

    let by_work = decided(lease(100, Breaks::Work));
    let admitted = [decided(None), decided(lease(0, Breaks::Presence))];

    assert_eq!(
        by_work,
        Err(NotBuilt("work under a hold whose lease work breaks"))
    );
    for verdict in admitted {
        assert_eq!(
            verdict.unwrap().act.map(|entry| entry.author),
            Ok(Author::Principal {
                principal: principal("ana"),
                seat: seat("agent", "ana"),
                capacity: Some(hold_7.clone()),
                chain: Vec::new(),
            })
        );
    }
}
