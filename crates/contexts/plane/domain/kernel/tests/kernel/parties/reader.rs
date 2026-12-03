// SPDX-License-Identifier: Apache-2.0
//! A reader in a capacity (§2, §8.3): what it reads in a capacity its seat binds, and where it
//! stops.

use munus_kernel::project::{Project, Read, Reader, Seen, Thing};
use munus_kernel::shape::ask::{NotBuilt, kind};
use munus_kernel::shape::ledger::{Grouped, Measure, Time};
use munus_kernel::shape::parties::{Capacity, Credential, Party};
use munus_kernel::shape::seats::{Hold, Seat};

use super::{binding, lending};
use crate::talk::{converse, kinds, name, seat};

/// A reader in the capacity of a seat its seat binds reads that seat; in a capacity it does not
/// hold, it stops as not built.
///
/// Scenario: ana, attending `agent/ana`, reads the seat `team/x` in the capacity of `team/x`,
/// which her seat binds by `hold-7`, where one task is unattended there and none gated; then
/// she reads it in the capacity of `team/z`, which her seat does not bind (§2, §8.3).
///
/// Expected behavior:
/// - the first read's rounds are, by kind, `Principal`, then `Chain`, `Holders`, `Role`,
///   `Measure` and `Measure`;
/// - she sees `team/x` with 1 unattended task, 0 gated, and not vacant;
/// - the second stops as not built, a reader in a capacity it does not hold.
#[test]
fn a_reader_in_the_capacity_of_a_seat_it_binds_reads_it() {
    let x = seat("team", "x");
    let mut world = lending();
    world.put::<kind::Holders>(x.clone(), vec![Hold::Live(binding("hold-7", "ana", "x"))]);
    for (measure, count) in [("unattended", 1), ("gated", 0)] {
        world.put::<kind::Measure>(
            (
                Measure {
                    name: name(measure),
                },
                vec![Grouped::Party(Party::Seat(x.clone()))],
                Time(0),
            ),
            count,
        );
    }
    let reading = |capacity: Seat| Read {
        reader: Reader {
            credential: Credential("ana".to_owned()),
            seat: seat("agent", "ana"),
            capacity: Some(Capacity::Seat(capacity)),
        },
        of: Thing::Seat(x.clone()),
    };

    let (seen, rounds) = converse::<Project>(&reading(x.clone()), &world);
    let (unheld, _) = converse::<Project>(&reading(seat("team", "z")), &world);

    assert_eq!(
        kinds(&rounds),
        ["Principal", "Chain Holders Role Measure Measure"]
    );
    assert_eq!(
        seen,
        Ok(Seen::Seat {
            unattended: 1,
            gated: 0,
            vacant: false,
        })
    );
    assert_eq!(
        unheld,
        Err(NotBuilt("a reader in a capacity it does not hold"))
    );
}
