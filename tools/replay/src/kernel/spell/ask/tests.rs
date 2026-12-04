// SPDX-License-Identifier: Apache-2.0
//! The kit's `ask`, an addition to one and an `answer` in the kernel's words, and an answer's
//! target read by the fact the space holds under its id.

use kernel::acts::{Answering, Asking, Made, Stated};
use kernel::saying::ask::{Addition, Answer, Ask, Member};
use kernel::saying::parent::Said;
use kernel::shape::ledger::{Amount, Digest, Fact, Id, Meter, Name, Space, Time};
use kernel::shape::saying::{ClosingRule, SetDefault};
use kernel::shape::seats::Seat;
use serde_json::{Map, Value, json};

use crate::driver::Built;
use crate::kernel::spell::{aimed, made};

/// Returns the kernel's act of `step`, or the words of what is not built.
fn act(step: &Value) -> Result<Made, String> {
    let step: Map<String, Value> = step.as_object().cloned().unwrap_or_default();
    match made(&step, &Space(Name("kit".to_owned())), "act-1") {
        Built::Answered(made) => Ok(made),
        Built::NotBuilt(what) => Err(what),
    }
}

/// The agent's seat `point`, in the kit's space.
fn agent(point: &str) -> Seat {
    Seat {
        space: Space(Name("kit".to_owned())),
        role: Name("agent".to_owned()),
        point: Name(point.to_owned()),
    }
}

/// An ask, an addition to one, and an answer with and without a kind are spelled as the kernel's.
///
/// Scenario: the kit's steps: ana asks `agent/bo`, expecting `agent/cy` and `bo`, a name that is no
/// seat, with the escalation `agent/di`, under `majority`, its deadline 100, its default
/// `escalate`, under the turn `u`, with a budget of 1 on `money`; ana adds `agent/di` to `@set1`;
/// cy answers `@set1` with the kind `yes`, and with none; and ana asks with no line (§4.7, §7).
///
/// Expected behavior:
/// - the ask is the kernel's ask of `agent/bo`, its members a seat and a name in their order, its
///   escalation, line, deadline, default, turn and budget as stated;
/// - the addition is the kernel's addition of `agent/di` to `@set1`;
/// - the answer with a kind is an answer of the set it names with that kind, and the one with none
///   an answer of a task, which the target's fact decides;
/// - an ask with no line is not built, in words that say so.
#[test]
fn an_ask_an_addition_and_an_answer_are_the_kernel_s() {
    let ask = json!({"do": "act", "act": "ask", "by": "ana", "as": "agent/ana", "to": "agent/bo",
                     "content": "q", "expected": ["agent/cy", "bo"], "escalation": ["agent/di"],
                     "line": "majority", "deadline": 100, "default": "escalate", "turn": "u",
                     "budget": {"money": 1}});
    let addition = json!({"do": "act", "act": "ask", "by": "ana", "as": "agent/ana",
                          "set": "@set1", "add": ["agent/di"]});
    let kinded = json!({"do": "act", "act": "answer", "by": "cy", "as": "agent/cy",
                        "to": "@set1", "kind": "yes"});
    let bare = json!({"do": "act", "act": "answer", "by": "cy", "as": "agent/cy", "to": "@set1"});
    let lineless = json!({"do": "act", "act": "ask", "by": "ana", "as": "agent/ana",
                          "to": "agent/bo", "content": "q", "expected": ["agent/cy"]});

    assert_eq!(
        act(&ask).map(|made| made.stated),
        Ok(Stated::Ask(Asking::Ask(Ask {
            to: agent("bo"),
            content: Digest("\"q\"".to_owned()),
            expected: vec![
                Member::Seat(agent("cy")),
                Member::Name(Name("bo".to_owned()))
            ],
            escalation: vec![Member::Seat(agent("di"))],
            line: ClosingRule::Majority,
            deadline: Some(Time(100)),
            default: SetDefault::Escalate,
            turn: Some(Said::Turn(Name("u".to_owned()))),
            budget: vec![(Meter(Name("money".to_owned())), Amount(1))],
        })))
    );
    assert_eq!(
        act(&addition).map(|made| made.stated),
        Ok(Stated::Ask(Asking::Addition(Addition {
            set: Id("@set1".to_owned()),
            members: vec![Member::Seat(agent("di"))],
        })))
    );
    assert_eq!(
        act(&kinded).map(|made| made.stated),
        Ok(Stated::Answer(Answering::Set(Answer {
            set: Id("@set1".to_owned()),
            kind: Name("yes".to_owned()),
        })))
    );
    assert_eq!(
        act(&bare).map(|made| made.stated),
        Ok(Stated::Answer(Answering::Task(Id("@set1".to_owned()))))
    );
    assert_eq!(
        act(&lineless).map(|made| made.stated),
        Err("act ask: an ask with no line".to_owned())
    );
}

/// An answer's target is read by the fact the space holds under its id: a set makes it an answer
/// of the ask, of the kind `answer`; a kind stated of what is no set is not built.
///
/// Scenario: an answer of `@set1` with no kind, where the space holds a set under it; the same
/// where it holds nothing; and an answer of `@task1` with the kind `yes`, where the space holds
/// nothing under it (§4.3, §4.7).
///
/// Expected behavior:
/// - the answer of the set is the kernel's answer of the ask `@set1`, of the kind `answer`;
/// - where nothing is held it stays an answer of a task;
/// - the answer with a kind of what is no set is not built, in words that say so.
#[test]
fn an_answer_s_target_is_read_by_the_fact_held_under_its_id() {
    let bare = act(
        &json!({"do": "act", "act": "answer", "by": "cy", "as": "agent/cy",
                          "to": "@set1"}),
    )
    .unwrap();
    let kinded = act(
        &json!({"do": "act", "act": "answer", "by": "bo", "as": "agent/bo",
                            "to": "@task1", "kind": "yes"}),
    )
    .unwrap();
    let set = Fact::Set(kernel::saying::ask::opened(
        &Ask {
            to: agent("bo"),
            content: Digest("q".to_owned()),
            expected: vec![Member::Seat(agent("cy"))],
            escalation: Vec::new(),
            line: ClosingRule::One,
            deadline: None,
            default: SetDefault::Stop,
            turn: None,
            budget: Vec::new(),
        },
        kernel::saying::ask::Opening {
            id: Id("@set1".to_owned()),
            root: Id("@message1".to_owned()),
            sender: agent("ana"),
            principal: kernel::shape::parties::Principal(Name("ana".to_owned())),
            expected: vec![agent("cy")],
            escalation: Vec::new(),
            parent: None,
        },
        Time(0),
    ));
    let of_set = aimed(bare.clone(), |_| Some(&set));
    let of_nothing = aimed(bare, |_| None);
    let of_task = aimed(kinded, |_| None);

    let stated = |built: Built<Made>| match built {
        Built::Answered(made) => Ok(made.stated),
        Built::NotBuilt(what) => Err(what),
    };
    assert_eq!(
        stated(of_set),
        Ok(Stated::Answer(Answering::Set(Answer {
            set: Id("@set1".to_owned()),
            kind: Name("answer".to_owned()),
        })))
    );
    assert_eq!(
        stated(of_nothing),
        Ok(Stated::Answer(Answering::Task(Id("@set1".to_owned()))))
    );
    assert_eq!(
        stated(of_task),
        Err("act answer: an answer that states a kind, of what is no set of an ask".to_owned())
    );
}
