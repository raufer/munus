// SPDX-License-Identifier: Apache-2.0
//! The order in which a selection meets the checks that its addresses and its shape share (§8.1):
//! a refusal is the first check's, and of a lookup, the first address's that misses.

use munus_kernel::shape::machine::{Refusal, Values};
use munus_kernel::shape::seats::Seat;

use super::selected;
use crate::saying::acts::{AGENTS, by, refusal};
use crate::saying::world::World;
use crate::talk::{name, seat};

/// A selection that names a seat twice and is past the line on its size is refused for its
/// repeated seat.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana sends `x` to a selection of 10,002
/// agents' seats, past the line of 10,000 on a selection's size, whose last seat is its first again
/// (§8.1: "a selection's repeated seats, then its size").
///
/// Expected behavior:
/// - it is refused `selection_repeats`, under no guard.
#[test]
fn a_selection_both_repeated_and_past_its_size_is_refused_for_its_repeated_seat() {
    let mut world = World::new(&AGENTS, &[]);
    let mut many: Vec<Seat> = (0..=10_000)
        .map(|n| seat("agent", &format!("s{n}")))
        .collect();
    many.push(seat("agent", "s0"));

    let came = by(&mut world, "ana", selected(&many, None, 0, None));

    assert_eq!(came, Ok(Err(refusal("selection_repeats"))));
}

/// A selection with two addresses whose roles are not declared is refused at the first of them in
/// the order stated, with the nearest declared roles of that address.
///
/// Scenario: in a space whose owner declared the roles `agent` and `review`, with the agents ana,
/// bo, cy and di, ana sends `x` to the selection of `agent/bo`, `agnt/cy` and `reviw/x`, neither
/// `agnt` nor `reviw` declared, the nearest declared role of the first being `agent` and of the
/// second `review` (§3.1; §8.1: an address that does not exist is a lookup that missed, refused with
/// the nearest valid values).
///
/// Expected behavior:
/// - it is refused `undeclared`, under no guard, with `agent` alone as the nearest declared role.
#[test]
fn a_selection_is_refused_undeclared_with_the_nearest_roles_of_its_first_address_that_misses() {
    let mut world = World::new(&AGENTS, &[]);
    let to = vec![seat("agent", "bo"), seat("agnt", "cy"), seat("reviw", "x")];

    let came = by(&mut world, "ana", selected(&to, None, 0, None));

    assert_eq!(
        came,
        Ok(Err(Refusal {
            code: name("undeclared"),
            rule: None,
            values: Values::Nearest(vec![name("agent")]),
        }))
    );
}
