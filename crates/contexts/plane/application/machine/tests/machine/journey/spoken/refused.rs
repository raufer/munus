// SPDX-License-Identifier: Apache-2.0
//! What the machine answers in the wire's words an act the plane refused, with its reason and the
//! guard that refused; one refused with a code the wire's registry does not hold, which stops; and
//! a retry under an act's id, answered the receipt the act was recorded with.

use kernel::shape::ledger::Time;
use kernel::shape::rules::{Bound, Line};
use munus_machine::{Acted, Admission, Failed, Standing};
use store::Error;
use store_suite::Point as Lost;
use wire::{Refusal, Text};

use super::{Names, receipt, spoken};
use crate::space::{DAY, World, declare, name, register};

/// A space whose owner declared `agent`, where `bo` and `ana` each took a seat, with the lines
/// `standing`.
fn registered(place: &str, standing: Vec<Standing>) -> World {
    let mut world = World::new(place, standing);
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

/// The lines of a space where the limit for a pair is one message a day, and `repeats` stands at
/// its default.
fn one_a_day() -> Vec<Standing> {
    (Standing::defaults().into_iter())
        .filter(|standing| {
            standing.guard == name("repeats") || standing.guard == name("limit for a pair")
        })
        .map(|standing| {
            if standing.guard == name("limit for a pair") {
                Standing {
                    guard: standing.guard,
                    line: Line {
                        bound: Bound::PerWindow {
                            count: 1,
                            window: Time(DAY),
                        },
                    },
                }
            } else {
                standing
            }
        })
        .collect()
}

/// The line of ana's send of `text` to `agent/bo` under the id `id`.
fn sending(id: &str, text: &str) -> String {
    format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{text}"}}"#
    )
}

/// A refusal carries its reason, the kernel's code, and the guard that refused, where one did.
///
/// Scenario: through the machine, in a space whose limit for a pair is one message a day (§6.7),
/// where the owner declared `agent` and bo and ana registered: ana sends `one` to `agent/bo` under
/// `a1`; then `two` under `a2`; then `three` under `a1` again; bo takes the first task and pulls it
/// into the turn `u`; an hour later, when the turn has ended (§10), bo attends `u`.
///
/// Expected behavior:
/// - the first send is answered its receipt, naming `task-1`, admitted;
/// - the second is refused `pair`, of the code `refused`, by the guard `limit for a pair`;
/// - the third is refused `id_conflict`, by no guard: another act under an id one is recorded
///   under (§8.1, step 2);
/// - the attend is refused `turn_ended`, by no guard;
/// - each refusal carries the wire's message and fix of its reason.
#[test]
fn a_refusal_carries_its_reason_and_the_guard_that_refused() {
    let world = registered("spoken-refused", one_a_day());
    let first = sending("a1", "one");

    let sent = spoken(&world, "ana", &first);
    let past = spoken(&world, "ana", &sending("a2", "two"));
    let conflict = spoken(&world, "ana", &sending("a1", "three"));
    let take =
        r#"{"id":"b1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;
    let taken = spoken(&world, "bo", take);
    world
        .pull("bo", crate::space::agent("bo"), "u", &["task-1"])
        .unwrap();
    world.at(3_600);
    let attend = r#"{"id":"b2","act":"attend","as":{"seat":"agent/bo"},"declared":["u"]}"#;
    let ended = spoken(&world, "bo", attend);

    assert_eq!(
        sent,
        Ok(Acted::Receipt(receipt(&first, Names::Task("task-1"))))
    );
    assert_eq!(
        past,
        Ok(Acted::Refused {
            refusal: Refusal::pair(),
            rule: Some(Text::new("limit for a pair").unwrap()),
        })
    );
    assert_eq!(
        conflict,
        Ok(Acted::Refused {
            refusal: Refusal::id_conflict(),
            rule: None,
        })
    );
    assert!(matches!(taken, Ok(Acted::Receipt(_))), "{taken:?}");
    assert_eq!(
        ended,
        Ok(Acted::Refused {
            refusal: Refusal::turn_ended(),
            rule: None,
        })
    );
    let Ok(Acted::Refused { refusal, .. }) = &past else {
        panic!("the second send was not refused: {past:?}");
    };
    assert_eq!(
        (
            refusal.code(),
            refusal.reason(),
            refusal.message(),
            refusal.fix()
        ),
        (
            wire::Code::Refused,
            &wire::Open::Known(wire::Reason::Pair),
            wire::Reason::Pair.message(),
            wire::Reason::Pair.fix()
        )
    );
}

/// An act the plane refused with a code the wire's registry does not hold stops as not built,
/// naming the code, and writes nothing to the ledger.
///
/// Scenario: through the machine, where the owner declared `agent` and bo and ana registered, bo
/// attends, as `{"seat":"agent/bo"}`, the turn `u`, which he never opened: the kernel refuses it
/// `no_such_turn` (§8.1), a code the wire's registry does not hold.
///
/// Expected behavior:
/// - the attend stops as not built, naming the code `no_such_turn` and saying the wire's registry
///   does not hold it;
/// - the ledger holds the three entries before it, and nothing else.
#[test]
fn a_refusal_whose_code_the_wire_s_registry_does_not_hold_stops_as_not_built() {
    let world = registered("spoken-unregistered", crate::space::lines());
    let attend = r#"{"id":"b1","act":"attend","as":{"seat":"agent/bo"},"declared":["u"]}"#;

    let stopped = spoken(&world, "bo", attend);

    assert_eq!(
        stopped,
        Err(Failed::NotBuilt(
            "the plane refused the act `no_such_turn`, a code the wire's registry does not hold"
                .to_owned()
        ))
    );
    assert_eq!(world.ledger().len(), 3);
}

/// A retry under an act's id is answered the receipt the act was recorded with, whether its first
/// answer came or was lost.
///
/// Scenario: through the machine, where the owner declared `agent` and bo and ana registered, ana
/// sends `status?` to `agent/bo` under `a1`, and its answer is lost on the way back (the suite's
/// `BeforeTheAnswer`); she makes the same act again under `a1`, twice.
///
/// Expected behavior:
/// - the first is answered unsure, with the store's `Unavailable`;
/// - each retry is answered the receipt naming `task-1`, admitted, the same both times;
/// - the ledger holds the send's entry once.
#[test]
fn a_retry_under_an_act_s_id_is_answered_the_receipt_it_was_recorded_with() {
    let world = registered("spoken-retry", crate::space::lines());
    let line = sending("a1", "status?");
    world.machine.store().inner().arm(Lost::BeforeTheAnswer);

    let first = spoken(&world, "ana", &line);
    let again = spoken(&world, "ana", &line);
    let once_more = spoken(&world, "ana", &line);

    let recorded = Acted::Receipt(receipt(&line, Names::Task("task-1")));
    assert_eq!(first, Err(Failed::Unsure(Error::Unavailable)));
    assert_eq!(again, Ok(recorded.clone()));
    assert_eq!(once_more, Ok(recorded));
    assert_eq!(world.ledger().len(), 4);
}
