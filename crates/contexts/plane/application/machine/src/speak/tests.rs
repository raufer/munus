// SPDX-License-Identifier: Apache-2.0
//! What no wire form reaches yet: the receipt of a gated act, since what a send gated at its
//! admission waits as is named by its own kind, never as a task; and the reason of each code of the
//! kernel's, a signal's among them.

use kernel::shape::ledger::{Id, Name, Outcome, Space};
use kernel::shape::machine::{Receipt as Answered, Referred, Refusal as Refused, Values};
use wire::{Act, ActOutcome, Code, Fact, FactKind, Open, Reason, Text};

use super::{Acted, made, receipt, refused};

/// The facts the receipt of the act `line` names, made by bo, where the kernel answered it with
/// the fact `id`, recorded with `outcome`; and the outcome the receipt carries.
fn named(line: &str, id: &str, outcome: Outcome) -> (Vec<Fact>, Option<Open<ActOutcome>>) {
    let act: Act = serde_json::from_str(line).unwrap();
    let space = Space(Name("work".to_owned()));
    let made = made(&space, &Text::new("bo").unwrap(), &act).unwrap();
    let answered = Answered {
        refers: Referred::One(Id(id.to_owned())),
        outcome: Some(outcome),
    };
    let receipt = receipt(&act, &made, Some(&answered)).unwrap();
    (receipt.opened, receipt.outcome)
}

/// The fact of the kind `kind` and the id `id`, alone.
fn one(kind: FactKind, id: &str) -> Vec<Fact> {
    vec![Fact::new(kind, Text::new(id).unwrap())]
}

/// A gated send's receipt names the gated act it waits as by its own kind; a take of a task a
/// gated act opened names the task.
///
/// Scenario: the kernel's answer to a send of bo's to `agent/ana`, gated at its admission (§5),
/// refers to the gated act `gated-1` with the outcome `gated`; its answer to bo's take of the task
/// `task-1`, which opened at a gated act's pass, refers to the task, with the outcome `gated` too.
///
/// Expected behavior:
/// - the send's receipt names `gated-1` as a gated act, with the outcome `gated`;
/// - the take's receipt names `task-1` as a task, with the outcome `gated`.
#[test]
fn a_gated_send_s_receipt_names_its_gated_act_by_its_own_kind() {
    let to_ana = r#"{"id":"s1","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana"],"content":"hi"}"#;
    let of_task =
        r#"{"id":"t1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;
    let gated = Some(Open::Known(ActOutcome::Gated));

    let sent = named(to_ana, "gated-1", Outcome::Gated);
    let taken = named(of_task, "task-1", Outcome::Gated);

    assert_eq!(sent, (one(FactKind::GatedAct, "gated-1"), gated.clone()));
    assert_eq!(taken, (one(FactKind::Task, "task-1"), gated));
}

/// Each reason that the wire's registry holds for the plane is the answer to the kernel's code of
/// its name, with the guard that refused, where one did.
///
/// Scenario: for each reason of the registry whose code is `refused`, the kernel's refusal of that
/// code, once by no guard and once by a guard; an `id_conflict` names the fact recorded, as the
/// kernel's does. `not_held` and `fetch_unnamed` are the kernel's refusals of a pull, and the others
/// of an act (§8.1).
///
/// Expected behavior:
/// - each is answered as the refusal of that reason, and never stops as not built;
/// - each carries the guard as its rule, where one refused, and none otherwise;
/// - the five reasons of a refused act of a task's holder, a `cancel`, a turn and a pull are among
///   them.
#[test]
fn each_reason_of_the_plane_is_the_answer_to_the_kernel_s_code_of_its_name() {
    let mut answered = Vec::new();
    for reason in (Reason::ALL.iter()).filter(|reason| reason.code() == Code::Refused) {
        for rule in [None, Some("a guard")] {
            let acted = refused(&Refused {
                code: Name(reason.name().to_owned()),
                rule: rule.map(|rule| Name(rule.to_owned())),
                values: if *reason == Reason::IdConflict {
                    Values::Recorded(Id("task-1".to_owned()))
                } else {
                    Values::None
                },
            });

            let Ok(Acted::Refused {
                refusal,
                rule: carried,
            }) = acted
            else {
                panic!("{}: {acted:?}", reason.name());
            };
            assert_eq!(refusal.reason(), &Open::Known(*reason));
            assert_eq!(carried.as_ref().map(Text::as_str), rule);
        }
        answered.push(reason.name());
    }
    for named in [
        "not_custodian",
        "not_owed",
        "no_such_turn",
        "not_held",
        "fetch_unnamed",
    ] {
        assert!(answered.contains(&named), "{named}");
    }
}
