// SPDX-License-Identifier: Apache-2.0
//! The receipt of a gated act: what a send gated at its admission waits as is named by its own
//! kind, never as a task, which no wire form reaches yet; and the one lookup by which an act's and a
//! signal's refusal each find a reason.

use kernel::shape::ledger::{Id, Name, Outcome, Space};
use kernel::shape::machine::{Receipt as Answered, Referred, Refusal, Values};
use wire::{Act, ActOutcome, Fact, FactKind, Open, Text};

use super::{REASONS, made, reason, receipt};
use crate::machine::Failed;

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

/// An act's and a signal's refusal find the same reason by one lookup, and one whose code the wire's
/// registry does not hold stops, naming the code and the guard that refused, for each.
///
/// Scenario: for each code the registry holds, the kernel's refusal of that code by the guard
/// `pair`, carrying the id recorded, of an act and of a signal; and a refusal of the code `rate`,
/// which it does not hold, by the guard `rate`, and by none, of each.
///
/// Expected behavior:
/// - a registered code is the same refusal of both, of the reason it names, with the guard;
/// - `rate` stops as not built, saying whether it was an act or a signal, with the guard where one
///   refused.
#[test]
fn an_act_s_and_a_signal_s_refusal_find_their_reason_by_one_lookup() {
    let refused = |code: &str, rule: Option<&str>| Refusal {
        code: Name(code.to_owned()),
        rule: rule.map(|rule| Name(rule.to_owned())),
        values: Values::Recorded(Id("task-1".to_owned())),
    };
    for (code, _) in REASONS {
        let of_an_act = reason("act", &refused(code, Some("pair")));
        let (refusal, rule) = of_an_act.clone().unwrap();

        let word = serde_json::to_value(refusal.reason()).unwrap();
        assert_eq!(word, code);
        assert_eq!(rule, Some(Text::new("pair").unwrap()));
        assert_eq!(reason("signal", &refused(code, Some("pair"))), of_an_act);
    }
    for what in ["act", "signal"] {
        let stop = format!(
            "the plane refused the {what} `rate`, a code the wire's registry does not hold"
        );
        let by = format!("{stop}, by the guard `rate`");
        assert_eq!(
            reason(what, &refused("rate", Some("rate"))),
            Err(Failed::NotBuilt(by))
        );
        assert_eq!(
            reason(what, &refused("rate", None)),
            Err(Failed::NotBuilt(stop))
        );
    }
}
