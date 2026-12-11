// SPDX-License-Identifier: Apache-2.0
//! A fault of the conversation itself: one the kernel's decider gives where its answers do not
//! fit together, a decider that gives no output in the rounds a conversation holds, a line of the
//! setting the machine reads a window from that has another shape, and a count past what the
//! kernel's signed count holds. Each is answered as that fault at the first conversation.

use kernel::shape::ask::{Decider, Heard, Round, Stop, kind};
use kernel::shape::ledger::{Id, Time};
use kernel::shape::rules::{Bound, Line};
use munus_machine::{Admission, Failed, Standing};

use super::tried;
use crate::space::{World, agent, answered, declare, lines, made, name, principal, register, send};

/// A space whose setting holds the lines `standing`, where the owner declared `agent` and `bo` and
/// `ana` each took a seat of it.
fn seated(space: &str, standing: Vec<Standing>) -> World {
    let mut world = World::new(space, standing);
    for (who, stated) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(matches!(
            world.act(who, None, stated),
            Ok(Admission::Landed { .. })
        ));
    }
    world
}

/// What ana's send of `x` to `agent/bo` in `world` came to, and how many times it read the
/// store's time.
fn sends(world: &World) -> (Result<Admission, Failed>, usize) {
    let sent = made("ana", Some(agent("ana")), "x", send(agent("bo"), "x"));
    tried(world.machine.store(), || {
        answered(world.machine.admit(&principal("ana"), &sent, b"x"))
    })
}

/// The line of the guard `guard` at `bound`.
fn line(guard: &str, bound: Bound) -> Vec<Standing> {
    vec![Standing {
        guard: name(guard),
        line: Line { bound },
    }]
}

/// A decider that names one more hold to read at each round, and never gives its output.
struct Endless;

impl Decider for Endless {
    type Happened = ();
    type Output = Heard;

    fn reads((): &(), _: Time, round: &mut Round<'_>) {
        let mut n = 0;
        while round.read::<kind::Hold>(Id(format!("hold-{n}"))).is_some() {
            n += 1;
        }
    }

    fn checks((): &(), _: Time, _: &mut Round<'_>) -> Result<Heard, Stop> {
        Err(Stop::Ask)
    }
}

/// A fault the kernel's decider gives is answered as that fault at the first conversation, never
/// decided again.
///
/// Scenario: a space whose setting holds the line on hops as a length of 5 seconds, a shape the
/// guard does not count by; the owner declared `agent`, and bo and ana took their seats. Ana sends
/// `x` to `agent/bo`, whose decider reads the line.
///
/// Expected behavior:
/// - the send fails as the decider's fault, a line of another shape than its guard's own;
/// - it read the store's time once: one conversation.
#[test]
fn a_fault_the_decider_gives_is_answered_as_that_fault_at_the_first_conversation() {
    let world = seated("a decider's fault", line("hops", Bound::Length(Time(5))));

    let (sent, tries) = sends(&world);

    assert_eq!(
        sent,
        Err(Failed::Fault(
            "a guard's line of another shape than its own".to_owned()
        ))
    );
    assert_eq!(tries, 1);
}

/// A decider that gives no output in the rounds a conversation holds is a fault at the first
/// conversation, never decided again.
///
/// Scenario: the space where the owner declared `agent` and bo and ana took their seats; a decider
/// of a signal, made for the test, that names one more hold to read at each round and never gives
/// its output, heard as bo; no decider of the kernel's reaches the bound in any test.
///
/// Expected behavior:
/// - the signal fails as a fault: no output in 16 rounds;
/// - it read the store's time once, and the store 16 times, a read a round: one conversation.
#[test]
fn a_decider_with_no_output_in_sixteen_rounds_is_a_fault_at_the_first_conversation() {
    let world = seated("no output", lines());
    let (store, reads) = (world.machine.store(), world.machine.store().reads());

    let (heard, tries) = tried(store, || {
        answered(world.machine.signal::<Endless>(&principal("bo"), &()))
    });

    assert_eq!(
        heard.map(|_| ()),
        Err(Failed::Fault(
            "the decider gave no output in 16 rounds".to_owned()
        ))
    );
    assert_eq!((tries, store.reads() - reads), (1, 16));
}

/// A line of `repeats` of another shape than a window's is a fault where the machine reads the
/// window from it, at the first conversation.
///
/// Scenario: a space whose setting holds the line on repeats as a count of 3, where its guard
/// counts over a length; the owner declared `agent`, and bo and ana took their seats. Ana sends `x`
/// to `agent/bo`, which counts her repeats over the line's window.
///
/// Expected behavior:
/// - the send fails as a fault that names the line of `repeats` and the kernel's words;
/// - it read the store's time once: one conversation.
#[test]
fn a_line_of_repeats_of_another_shape_is_a_fault_at_the_first_conversation() {
    let world = seated("a window's line", line("repeats", Bound::Count(3)));

    let (sent, tries) = sends(&world);

    assert_eq!(
        sent,
        Err(Failed::Fault(
            "the line of `repeats`: Fault(Fault(\"a guard's line of another shape than its \
             own\"))"
                .to_owned()
        ))
    );
    assert_eq!(tries, 1);
}

/// A count the store answers past 2^63 is a fault at the first conversation, never decided again.
///
/// Scenario: the space where the owner declared `agent` and bo and ana took their seats, its
/// setting the line on repeats; the store then answers every count as the most 64 unsigned bits
/// hold. Ana sends `x` to `agent/bo`, which counts her repeats.
///
/// Expected behavior:
/// - the send fails as a fault that names the count and its measure;
/// - it read the store's time once: one conversation.
#[test]
fn a_count_past_2_63_is_a_fault_at_the_first_conversation() {
    let world = seated("a count past", lines());
    world.machine.store().twist().count_past();

    let (sent, tries) = sends(&world);

    assert_eq!(
        sent,
        Err(Failed::Fault(
            "the count 18446744073709551615 of `repeats` is past 2^63".to_owned()
        ))
    );
    assert_eq!(tries, 1);
}
