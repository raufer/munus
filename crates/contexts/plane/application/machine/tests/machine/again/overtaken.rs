// SPDX-License-Identifier: Apache-2.0
//! A call that another writer overtakes at every try: each of its conversations finds the head
//! moved, since a step lands before its second read, and once its tries are spent it answers the
//! store's `unavailable`, as a store busy past its lock does, and never a fault: other writers'
//! steps landed first, none of its tries landed its own, and the same call made again may land.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Weak};

use kernel::admit::pull::Fetch;
use kernel::project::{Read, Reader, Thing};
use kernel::saying::turn::Pull;
use kernel::shape::ledger::Id;
use kernel::shape::parties::Credential;
use munus_machine::{Admission, Failed, Machine};
use store::Error;
use store_embedded::Embedded;
use wire::{Signal, Text};

use crate::journey::wait::{Nudged, message, reading, sent};
use crate::moving::{Point, Shared};
use crate::space::{Hands, agent, answered, made, name, principal, register, send};

/// Another writer, and how many seats it has landed so far.
struct Writer {
    /// The machine it lands through, on the same store and anchor.
    machine: Machine<Embedded<Hands>, Shared>,
    /// How many seats it has landed.
    landed: AtomicUsize,
}

/// Lets `writer` land a seat before the second read `machine` makes from now on, and again before
/// the second read after that one, while `on` holds and it has landed fewer than `most`: each
/// conversation pins its head at its first read and finds it moved at its second.
fn overtaking(machine: Weak<Nudged>, writer: Arc<Writer>, on: Arc<AtomicBool>, most: usize) {
    let Some(overtaken) = machine.upgrade() else {
        return;
    };
    overtaken.store().arm(Point::Read(1), move || {
        if on.load(Ordering::SeqCst) && writer.landed.load(Ordering::SeqCst) < most {
            let who = format!("p{}", writer.landed.fetch_add(1, Ordering::SeqCst));
            let seat = made(&who, None, &format!("{who}'s seat"), register(&who));
            let came = answered(writer.machine.admit(&principal(&who), &seat, b"content"));
            assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
            overtaking(machine, writer, on, most);
        }
    });
}

/// What `call` comes to through a machine of a space where `ana` has sent `status?` to `agent/bo`,
/// due at 5, the clock at `at`, while another machine on the same store lands a seat of a principal
/// of its own before every second read the first makes; and how many seats it landed.
fn overtaken(at: u64, call: impl FnOnce(&Nudged) -> Option<Failed>) -> (Option<Failed>, usize) {
    overtaken_at_most("overtaken", (at, usize::MAX), call)
}

/// What `call` comes to as [`overtaken`] says, in the space `space`, at `at`, while the other
/// writer lands at most `most` seats; and how many it landed.
fn overtaken_at_most(
    space: &str,
    (at, most): (u64, usize),
    call: impl FnOnce(&Nudged) -> Option<Failed>,
) -> (Option<Failed>, usize) {
    let (world, machine, _bells) = sent(space, Some(5));
    world.at(at);
    let machine = Arc::new(machine);
    let writer = Arc::new(Writer {
        machine: world.another(),
        landed: AtomicUsize::new(0),
    });
    let on = Arc::new(AtomicBool::new(true));
    overtaking(
        Arc::downgrade(&machine),
        Arc::clone(&writer),
        Arc::clone(&on),
        most,
    );
    let failed = call(&machine);
    on.store(false, Ordering::SeqCst);
    (failed, writer.landed.load(Ordering::SeqCst))
}

/// Every call that another writer overtakes at each of its tries answers the store's
/// `unavailable`, never a fault: an act, a read, a wait, a pull, the wire's pull and a pass of the
/// courier.
///
/// Scenario: in a space of its own for each, where `ana` has sent `status?` to `agent/bo`, due at
/// 5, another machine on the same store lands a seat of a principal of its own before every second
/// read the first machine makes. Through the first: `ana` sends `ping?` to `agent/bo`; `bo` reads
/// his seat; `ana` waits on `message-1`; `bo` pulls `task-1` in the turn `u1`, and in the wire's
/// words; and, the clock at 5, the courier passes over the space.
///
/// Expected behavior:
/// - each of the six fails with the store's `unavailable`;
/// - the other writer landed more than one seat under each.
#[test]
fn every_call_overtaken_at_each_try_answers_the_store_s_unavailable_never_a_fault() {
    let (ana, bo) = (principal("ana"), principal("bo"));
    let seat = Read {
        reader: Reader {
            credential: Credential("bo".to_owned()),
            seat: agent("bo"),
            capacity: None,
        },
        of: Thing::Seat(agent("bo")),
    };
    let pull = Pull {
        credential: Credential("bo".to_owned()),
        seat: agent("bo"),
        at: agent("bo"),
        turn: name("u1"),
        fetch: vec![Id("task-1".to_owned())],
    };
    let spoken: Signal = serde_json::from_str(
        r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"u1","tasks":["task-1"]}}"#,
    )
    .unwrap();
    let ping = made(
        "ana",
        Some(agent("ana")),
        "ping?",
        send(agent("bo"), "ping?"),
    );

    let calls = [
        overtaken(0, |machine| {
            answered(machine.admit(&ana, &ping, b"content")).err()
        }),
        overtaken(0, |machine| answered(machine.read(&bo, &seat)).err()),
        overtaken(0, |machine| {
            answered(machine.wait(&ana, &reading("ana", message()), None)).err()
        }),
        overtaken(0, |machine| {
            answered(machine.signal::<Fetch>(&bo, &pull)).err()
        }),
        overtaken(0, |machine| {
            answered(machine.heard(&Text::new("bo").unwrap(), &spoken)).err()
        }),
        overtaken(5, |machine| answered(machine.react()).err()),
    ];

    for (failed, landed) in calls {
        assert_eq!(failed, Some(Failed::Store(Error::Unavailable)));
        assert!(landed > 1, "the other writer landed {landed} seats");
    }
}

/// An act overtaken at each of its first 63 tries lands at its 64th, and one overtaken at each of
/// 64 answers the store's `unavailable`: the machine decides a call 64 times before it gives up.
///
/// Scenario: two spaces of their own, each where `ana` has sent `status?` to `agent/bo`; in each,
/// another machine on the same store lands a seat of a principal of its own before every second
/// read the first machine makes, 63 times in the first and 64 in the second, and then no more.
/// Through the first machine, `ana` sends `ping?` to `agent/bo`.
///
/// Expected behavior:
/// - overtaken 63 times, the send lands, the other writer having landed 63 seats;
/// - overtaken 64 times, it fails with the store's `unavailable`, the other writer having landed
///   64.
#[test]
fn an_act_overtaken_63_times_lands_and_one_overtaken_64_times_is_unavailable() {
    let ping = made(
        "ana",
        Some(agent("ana")),
        "ping?",
        send(agent("bo"), "ping?"),
    );
    let sent_ping =
        |machine: &Nudged| answered(machine.admit(&principal("ana"), &ping, b"content")).err();

    let under = overtaken_at_most("overtaken-63", (0, 63), sent_ping);
    let at = overtaken_at_most("overtaken-64", (0, 64), sent_ping);

    assert_eq!(under, (None, 63));
    assert_eq!(at, (Some(Failed::Store(Error::Unavailable)), 64));
}
