// SPDX-License-Identifier: Apache-2.0
//! A gated act's nouns, and what meets one before it is built (§5): a rule's clause that gates a
//! send, an approval of a gated act and a read of one each stop as not built, in words that name
//! it.

use munus_kernel::acts::{Stated, Witnessed};
use munus_kernel::admit::Admit;
use munus_kernel::project::{Project, Read, Reader, Thing};
use munus_kernel::saying::send::Send;
use munus_kernel::shape::ask::{NotBuilt, kind};
use munus_kernel::shape::ledger::{Digest, Id};
use munus_kernel::shape::parties::{Chain, Credential};
use munus_kernel::shape::rules::{Clause, Gate, Layer, Modal};

use crate::talk::{converse, kinds, line, made, name, principal, registration, seat, sending};

/// A rule's clause that gates a send on an approval stops the send as not built, whatever its name
/// and its layer.
///
/// Scenario: ana sends `x` to bo, in the world of answers where the one rule in force is a clause
/// that gates the send on an approval (§5: an act waits because a rule says so; §6.1): the line of
/// the repeats guard that also gates, naming no witness, where the owner stands in; or a charter's
/// clause `two eyes`, which `must` hold and names bo and cy as its witnesses. What varies is the
/// clause.
///
/// Expected behavior:
/// - each stops as not built, as a rule that gates a send on an approval, and gives no verdict.
#[test]
fn a_rule_that_gates_a_send_on_an_approval_stops_it_whatever_its_name() {
    let mut repeats = line("repeats");
    repeats.gate = Some(Gate::Approval(Vec::new()));
    let two_eyes = Clause {
        name: name("two eyes"),
        layer: Layer::Charter,
        modal: Modal::Must,
        gate: Some(Gate::Approval(vec![principal("bo"), principal("cy")])),
        ..line("two eyes")
    };
    let send = made(
        "ana",
        Some(seat("agent", "ana")),
        "s1",
        Stated::Send(Send {
            to: seat("agent", "bo"),
            content: Digest("x".to_owned()),
            deadline: None,
            budget: Vec::new(),
            turn: None,
            parent: None,
        }),
    );

    for clause in [repeats, two_eyes] {
        let (decided, _) = converse::<Admit>(&send, &sending(vec![clause.clone()], 0));

        assert_eq!(
            decided.map(|_| ()),
            Err(NotBuilt("a rule that gates a send on an approval")),
            "{clause:?}"
        );
    }
}

/// An approval of a gated act stops as not built, once the entry under its id is looked up.
///
/// Scenario: cy, attending `agent/cy`, approves the gated act `gated-1` under the id `a1`, in a
/// world where nothing is recorded under that id (§5; §8.1, step 2: once the principal is known,
/// the entry under the act's id is asked for and nothing else).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`;
/// - it then stops as not built, as an approval of a gated act, and gives no verdict.
#[test]
fn an_approval_of_a_gated_act_stops_as_not_built_once_its_id_is_looked_up() {
    let cy = seat("agent", "cy");
    let approval = made(
        "cy",
        Some(cy.clone()),
        "a1",
        Stated::Witness(Witnessed::Approval(Id("gated-1".to_owned()))),
    );

    let (decided, rounds) = converse::<Admit>(&approval, &crate::talk::world(&["cy"], "a1", &[cy]));

    assert_eq!(kinds(&rounds), ["Principal", "Entry"]);
    assert_eq!(
        decided.map(|_| ()),
        Err(NotBuilt("an approval of a gated act"))
    );
}

/// A read of a gated act stops as not built, once its reader is known to attend the seat it reads
/// as.
///
/// Scenario: cy, attending `agent/cy` by its registration, reads the gated act `gated-1` as that
/// seat, in no capacity (§5: until it passes, only its author and those whose record would let it
/// pass see a gated act; §8.3).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Chain`;
/// - it then stops as not built, as a read of a gated act, and sees nothing.
#[test]
fn a_read_of_a_gated_act_stops_as_not_built() {
    let cy = seat("agent", "cy");
    let mut world = crate::talk::world(&["cy"], "r1", std::slice::from_ref(&cy));
    world.put::<kind::Chain>(
        (principal("cy"), cy.clone(), None),
        Some(Chain {
            registration: registration("cy", &cy, 2),
            binding: None,
        }),
    );
    let read = Read {
        reader: Reader {
            credential: Credential("cy".to_owned()),
            seat: cy,
            capacity: None,
        },
        of: Thing::Gated(Id("gated-1".to_owned())),
    };

    let (seen, rounds) = converse::<Project>(&read, &world);

    assert_eq!(kinds(&rounds), ["Principal", "Chain"]);
    assert_eq!(seen.map(|_| ()), Err(NotBuilt("a read of a gated act")));
}
