// SPDX-License-Identifier: Apache-2.0
//! Each way an act through the machine can go besides landing: refused and counted, stopped as
//! not built, decided again where the head moved, read again where a read found it moved, and
//! unsure where the commit's answer was lost. Each writes what it says and nothing else.

use kernel::acts::{Assigned, Stated};
use kernel::project::{Seen, Thing};
use kernel::saying::send::{Addressed, Send};
use kernel::seats::offer::Assign;
use kernel::shape::ledger::{Digest, Id, Space};
use kernel::shape::machine::Referred;
use munus_machine::{Admitted, Failed};
use store::Error;
use store_suite::Point as Lost;

use crate::moving::Point;
use crate::space::{World, agent, answered, declare, lines, made, name, principal, register, send};

/// A space where the owner declared `agent` and `bo` and `ana` each took a seat of it.
fn seated(name: &str) -> World {
    let mut world = World::new(name, lines());
    for (who, stated) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(matches!(
            world.act(who, None, stated),
            Ok(Admitted::Landed { .. })
        ));
    }
    world
}

/// `ana`'s send of `status?` to `agent/bo`.
fn status(world: &mut World) -> Result<Admitted, Failed> {
    world.act("ana", Some(agent("ana")), send(agent("bo"), "status?"))
}

/// The fact an act that landed opened or holds, by its receipt.
fn opened(came: &Result<Admitted, Failed>) -> Option<Referred> {
    match came {
        Ok(Admitted::Landed { verdict, .. }) => {
            verdict.receipt.clone().map(|receipt| receipt.refers)
        }
        Ok(Admitted::Refused { .. }) | Err(_) => None,
    }
}

/// The ids of the ledger's entries, in revision order.
fn ids(world: &World) -> Vec<String> {
    world.ledger().into_iter().map(|entry| entry.id.0).collect()
}

/// A refused act commits nothing on whose way nothing fell due, and each refusal is counted.
///
/// Scenario: `ana` sends `status?` to `agent/bo`, and twice again at once, each a repeat (§6.7).
///
/// Expected behavior:
/// - each repeat is refused, the first counted once and the second twice, with nothing
///   committed: the ledger reads the same after both as after the first send.
#[test]
fn a_refused_act_writes_nothing_and_is_counted() {
    let mut world = seated("refused");
    status(&mut world).unwrap();
    let before = world.ledger();

    let counts: Vec<_> = (0..2)
        .map(|_| match status(&mut world) {
            Ok(Admitted::Refused { at, counted, .. }) => (at, counted),
            other => panic!("not refused: {other:?}"),
        })
        .collect();

    assert_eq!(counts, vec![(None, 1), (None, 2)]);
    assert_eq!(world.ledger(), before);
}

/// An act whose decider asks what the machine has not built stops, naming it, and writes nothing:
/// no entry, and no id made.
///
/// Scenario: `ana` sends to a selection of one seat, `agent/bo`, whose digest the machine does
/// not answer (§4.7); then sends `status?` to `agent/bo`.
///
/// Expected behavior:
/// - the send to the selection stops as not built, naming the question `Digest`, and the ledger
///   reads as before it;
/// - the next send opens `task-1`: the stopped act made no id.
#[test]
fn an_act_that_asks_what_the_machine_has_not_built_stops_and_writes_nothing() {
    let mut world = seated("stopped");
    let before = world.ledger();
    let selection = Stated::Send(Send {
        to: Addressed::Selection(vec![agent("bo")]),
        content: Digest("status?".to_owned()),
        deadline: None,
        expires: None,
        budget: Vec::new(),
        turn: None,
        parent: None,
        about: None,
        reply_by: None,
        copies: 1,
        set: None,
    });

    let stopped = world.act("ana", Some(agent("ana")), selection);
    let after = world.ledger();
    let next = status(&mut world);

    assert_eq!(
        stopped,
        Err(Failed::NotBuilt(
            "the machine answers no question `Digest`".to_owned()
        ))
    );
    assert_eq!(after, before);
    assert_eq!(opened(&next), Some(Referred::One(Id("task-1".to_owned()))));
}

/// An act whose verdict makes an offer stops, since the machine spells no offer, and writes
/// nothing: so `Offered` is answered `false` only while no act the machine takes makes one.
///
/// Scenario: the owner assigns the seat `agent/cy` to `cy` (§3.3, rule 1).
///
/// Expected behavior:
/// - the assign stops as not built, naming the offer's kind, and the ledger reads as before it.
#[test]
fn an_act_that_makes_an_offer_stops_and_writes_nothing() {
    let mut world = seated("offered");
    let before = world.ledger();
    let assign = Stated::Assign(Assigned::Seat(Assign {
        seat: agent("cy"),
        to: principal("cy"),
    }));

    let stopped = world.act("owner", None, assign);

    assert_eq!(
        stopped,
        Err(Failed::NotBuilt(
            "the machine spells no fact of the kind `an offer`".to_owned()
        ))
    );
    assert_eq!(world.ledger(), before);
}

/// A commit that finds the head moved by another writer is not made: the act is decided again
/// at the new head, and lands after the other writer's.
///
/// Scenario: as `ana` sends `status?` to `agent/bo`, another machine on the same store and anchor
/// commits `cy`'s take of `agent/cy` between her conversation and her commit.
///
/// Expected behavior:
/// - the send lands, its entry at revision 5, after the take's at 4, and opens `task-2`: the
///   anchor moved past `task-1`, the id its first decision made, before that commit, so that the
///   id is never made again, whether or not a commit of it landed;
/// - the ledger reads the declaration, the three takes and the send, each once, in that order.
#[test]
fn a_commit_that_finds_the_head_moved_decides_again() {
    let mut world = seated("moved");
    let another = world.another();
    world.machine.store().arm(Point::Commit, move || {
        let made = crate::space::made("cy", None, "cy's take", register("cy"));
        assert!(matches!(
            answered(another.admit(&principal("cy"), &made, b"")),
            Ok(Admitted::Landed { .. })
        ));
    });

    let sent = status(&mut world);

    assert_eq!(opened(&sent), Some(Referred::One(Id("task-2".to_owned()))));
    assert_eq!(
        world
            .ledger()
            .iter()
            .map(|entry| entry.revision.0)
            .collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5]
    );
    assert_eq!(
        ids(&world),
        vec!["act-1", "act-2", "act-3", "cy's take", "act-4"]
    );
}

/// A read that finds the head moved under its conversation starts the conversation again, so
/// that nothing is decided on answers read at two heads.
///
/// Scenario: as `bo` reads his seat, whose decider reads his chain, the seat's holders and its
/// role, and then counts its tasks unattended and gated (§6.7), another machine commits `ana`'s
/// send to `agent/bo` after the count of the unattended and before the count of the gated.
///
/// Expected behavior:
/// - `bo` reads the seat as it stands after the send: one task unattended, none gated, held; not
///   the count of the unattended read before the send beside the count of the gated after it.
#[test]
fn a_read_at_a_moved_head_starts_the_conversation_again() {
    let world = seated("reread");
    let another = world.another();
    world.machine.store().arm(Point::Read(4), move || {
        let made = crate::space::made(
            "ana",
            Some(agent("ana")),
            "ana's send",
            send(agent("bo"), "status?"),
        );
        assert!(matches!(
            answered(another.admit(&principal("ana"), &made, b"")),
            Ok(Admitted::Landed { .. })
        ));
    });

    let seen = world.read("bo", agent("bo"), Thing::Seat(agent("bo")));

    assert_eq!(
        seen,
        Ok(Seen::Seat {
            unattended: 1,
            gated: 0,
            vacant: false,
        })
    );
}

/// A commit whose answer is lost is answered unsure: the act may have landed, and here it did.
///
/// Scenario: the store commits `ana`'s send of `status?` and its answer is lost on the way back
/// (the suite's `BeforeTheAnswer`).
///
/// Expected behavior:
/// - the send is answered unsure, with the store's `Unavailable`;
/// - the ledger holds it, as its last entry.
#[test]
fn an_answer_lost_after_the_commit_answers_that_the_act_may_have_landed() {
    let mut world = seated("unsure");
    world.machine.store().inner().arm(Lost::BeforeTheAnswer);

    let sent = status(&mut world);

    assert_eq!(sent, Err(Failed::Unsure(Error::Unavailable)));
    assert_eq!(ids(&world).last().map(String::as_str), Some("act-4"));
}

/// An act as a seat its principal does not attend is refused: the chain is read for the acting
/// principal's own registration, never another's that covers the seat.
///
/// Scenario: `ana`, who registered `agent/ana`, sends as `agent/bo`, which `bo` registered (§2).
///
/// Expected behavior:
/// - the send is refused `not_holder`, and nothing is committed.
#[test]
fn an_act_as_a_seat_its_principal_does_not_attend_is_refused() {
    let mut world = seated("unattended");
    let before = world.ledger();

    let came = world.act("ana", Some(agent("bo")), send(agent("ana"), "status?"));

    let refusal = match came {
        Ok(Admitted::Refused {
            verdict, at: None, ..
        }) => verdict.act.err().map(|refusal| refusal.code.0),
        other => panic!("not refused with nothing committed: {other:?}"),
    };
    assert_eq!(refusal.as_deref(), Some("not_holder"));
    assert_eq!(world.ledger(), before);
}

/// An act made in a space the machine does not serve is refused as the machine's fault, before
/// anything is read or written: a machine serves one space.
///
/// Scenario: `ana`'s send of `status?` to `agent/bo`, which lands in the space the machine serves,
/// made instead in the space `elsewhere`.
///
/// Expected behavior:
/// - the act fails as a fault that names the space, and is neither landed nor refused;
/// - the ledger reads as before it, and the same send in the machine's own space then opens
///   `task-1`: no id was made for the act refused.
#[test]
fn an_act_in_a_space_the_machine_does_not_serve_is_its_fault_and_writes_nothing() {
    let mut world = seated("elsewhere");
    let before = world.ledger();
    let mut elsewhere = made(
        "ana",
        Some(agent("ana")),
        "act-x",
        send(agent("bo"), "status?"),
    );
    elsewhere.space = Space(name("elsewhere"));

    let refused = answered(
        world
            .machine
            .admit(&principal("ana"), &elsewhere, b"content"),
    );

    assert_eq!(
        refused,
        Err(Failed::Fault(
            "the act is in the space `elsewhere`, which the machine does not serve".to_owned()
        ))
    );
    assert_eq!(world.ledger(), before);
    let next = status(&mut world);
    assert_eq!(opened(&next), Some(Referred::One(Id("task-1".to_owned()))));
}
