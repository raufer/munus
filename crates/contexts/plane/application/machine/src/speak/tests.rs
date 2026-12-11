// SPDX-License-Identifier: Apache-2.0
//! The receipt of a gated act: what a send gated at its admission waits as is named by its own
//! kind, never as a task, which no wire form reaches yet.

use kernel::shape::ledger::{Id, Name, Outcome, Space};
use kernel::shape::machine::{Receipt as Answered, Referred};
use wire::{Act, ActOutcome, Fact, FactKind, Open, Text};

use super::{made, receipt};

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
