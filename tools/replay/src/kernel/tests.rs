// SPDX-License-Identifier: Apache-2.0
//! Where the driver stops a vector because the text forbids what the model does, and which acts
//! apply what falls due on their chain themselves.

use kernel::admit::Admit;
use serde_json::{Map, Value, json};

use super::{Kernel, new, step, verdict};
use crate::driver::Built;

/// Returns a space with `settings` after `steps`, each an act that must be taken.
pub(super) fn after(settings: &Map<String, Value>, steps: &[Value]) -> Kernel {
    let Ok(Built::Answered(mut space)) = new(settings) else {
        panic!("no space");
    };
    for taken in steps {
        let taken = taken.as_object().cloned().unwrap_or_default();
        let taken_step = step::<Admit>(space, &taken);
        let Ok(Built::Answered((next, _))) = taken_step else {
            panic!("the setup was not taken: {taken_step:?}");
        };
        space = next;
    }
    space
}

/// Returns a space in which the owner declared `agent` and `review`, a role of two places, ana
/// took `agent/ana`, and bound `review/space` as `agent/ana`.
fn bound() -> Kernel {
    after(
        &Map::new(),
        &[
            json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
            json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "review", "declaration": {"places": 2, "eligible": "any"}}),
            json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
            json!({"do": "act", "act": "take", "by": "ana", "as": "agent/ana", "seat": "review/space"}),
        ],
    )
}

/// An `attend` made as a seat that parties hold stops the vector, in words that name the clause,
/// and one made as an agent's seat goes to admission.
///
/// Scenario: ana, who attends `agent/ana` and through it holds `review/space`, attends her turn
/// `u` as `review/space`, and then as `agent/ana` (§2, §4.6). The text has a principal act only as
/// a seat it attends, where the model searches for the agent's seat whose turn it is.
///
/// Expected behavior:
/// - as `review/space`, the driver gives no verdict and says the act is not built, naming §2:
///   the text refuses it and the model makes it as her agent's seat;
/// - as `agent/ana`, admission refuses it `no_such_turn`, since she pulled no turn `u`.
#[test]
fn an_attend_made_as_a_seat_that_parties_hold_stops_the_vector_and_as_an_agent_s_goes_on() {
    let space = bound();
    let attend = |made_as: &str| -> Map<String, Value> {
        json!({"do": "act", "act": "attend", "by": "ana", "as": made_as, "turn": "u"})
            .as_object()
            .cloned()
            .unwrap_or_default()
    };

    let as_review = verdict::<Admit>(&space, &attend("review/space"));
    let as_agent = verdict::<Admit>(&space, &attend("agent/ana"));

    assert_eq!(
        as_review.map(|built| match built {
            Built::NotBuilt(what) => what,
            Built::Answered(_) => String::new(),
        }),
        Ok(
            "act attend: an `attend` made as a seat that parties hold, where the text refuses it \
             and the model makes it as the agent's seat whose turn it is (§2)"
                .to_owned()
        )
    );
    let refused = match as_agent {
        Ok(Built::Answered((decided, _))) => decided.act.err().map(|refusal| refusal.code.0),
        Ok(Built::NotBuilt(_)) | Err(_) => None,
    };
    assert_eq!(refused, Some("no_such_turn".to_owned()));
}

/// A send's `turn` is spelled as what it said: `none` as `turn: none`, any other name as that
/// turn, and none at all where the step says nothing of it.
///
/// Scenario: three sends from ana to bo, saying `turn: "none"`, `turn: "u"`, and nothing of a
/// turn (§10).
///
/// Expected behavior:
/// - the first states `turn: none`, the second the turn `u`, the third nothing.
#[test]
fn a_send_s_turn_is_spelled_as_it_was_said() {
    use kernel::acts::Stated;
    use kernel::saying::parent::Said;
    use kernel::shape::ledger::{Name, Space};
    let space = Space(Name("kit".to_owned()));
    let turn = |said: Option<&str>| {
        let mut step = json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/bo", "content": "x"});
        if let (Some(said), Some(fields)) = (said, step.as_object_mut()) {
            fields.insert("turn".to_owned(), json!(said));
        }
        let step = step.as_object().cloned().unwrap_or_default();
        let Built::Answered(made) = super::spell::made(&step, &space, "act-1") else {
            return None;
        };
        let Stated::Send(send) = made.stated else {
            return None;
        };
        Some(send.turn)
    };

    assert_eq!(turn(Some("none")), Some(Some(Said::None)));
    assert_eq!(
        turn(Some("u")),
        Some(Some(Said::Turn(Name("u".to_owned()))))
    );
    assert_eq!(turn(None), Some(None));
}

/// The settings under which no guard has a line but repeats.
pub(super) fn unlined() -> Map<String, Value> {
    [
        "rate",
        "burst",
        "limit for a pair",
        "hops",
        "unattended",
        "gated",
        "share",
    ]
    .iter()
    .map(|name| ((*name).to_owned(), Value::Null))
    .collect()
}

/// Returns a space whose guards have no line but repeats, in which ana registered `agent/ana` and
/// `agent/an2`, bo `agent/bo` and cy `agent/cy`, and bo sent `x` to `agent/an2`, opening `task-1`.
fn two_seats() -> Kernel {
    after(
        &unlined(),
        &[
            json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
            json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
            json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/an2"}),
            json!({"do": "act", "act": "take", "by": "bo", "as": null, "seat": "agent/bo"}),
            json!({"do": "act", "act": "take", "by": "cy", "as": null, "seat": "agent/cy"}),
            json!({"do": "act", "act": "send", "by": "bo", "as": "agent/bo", "to": "agent/an2", "content": "x"}),
        ],
    )
}

/// `who`'s refusal of `task-1`, made as `made_as`.
fn refuse(who: &str, made_as: &str) -> Map<String, Value> {
    json!({"do": "act", "act": "refuse", "by": who, "as": made_as, "task": "task-1"})
        .as_object()
        .cloned()
        .unwrap_or_default()
}

/// An act on a task at another agent's seat its principal attends, made as the seat it names,
/// stops the vector, in words that name §2.
///
/// Scenario: ana attends `agent/ana` and `agent/an2`; bo sent `x` to `agent/an2`; ana refuses the
/// task as `agent/ana` (§2, §4.5).
///
/// Expected behavior:
/// - the driver gives no verdict and says the act is not built: the text refuses it, and the model
///   makes it as the task's seat.
#[test]
fn an_act_on_a_task_at_another_seat_of_its_principal_stops_the_vector() {
    let space = two_seats();

    let elsewhere = verdict::<Admit>(&space, &refuse("ana", "agent/ana"));

    assert_eq!(
        elsewhere.map(|built| match built {
            Built::NotBuilt(what) => what,
            Built::Answered(_) => String::new(),
        }),
        Ok(
            "act refuse: an act on a task at another agent's seat its principal attends, made as \
             the seat it names, where the text refuses it and the model makes it as the task's \
             seat (§2)"
                .to_owned()
        )
    );
}

/// The same act made as the task's own seat is not stopped: admission admits it.
///
/// Scenario: ana attends `agent/ana` and `agent/an2`; bo sent `x` to `agent/an2`; ana refuses the
/// task as `agent/an2` (§2, §4.5).
///
/// Expected behavior:
/// - the driver gives a verdict, and the refusal is admitted.
#[test]
fn an_act_on_a_task_made_as_its_own_seat_is_not_stopped() {
    let space = two_seats();

    let own = verdict::<Admit>(&space, &refuse("ana", "agent/an2"));

    let admitted = match own {
        Ok(Built::Answered((decided, _))) => decided.act.is_ok(),
        Ok(Built::NotBuilt(_)) | Err(_) => false,
    };
    assert!(admitted);
}

/// An act on a task at another agent's seat its principal does not attend is not stopped: the
/// kernel refuses it.
///
/// Scenario: cy attends only `agent/cy`; bo sent `x` to `agent/an2`; cy refuses the task as
/// `agent/cy` (§2, §4.5).
///
/// Expected behavior:
/// - the driver gives a verdict, and the act is refused `not_custodian`, as the model refuses it.
#[test]
fn an_act_on_a_task_at_a_seat_its_principal_does_not_attend_is_refused_and_not_stopped() {
    let space = two_seats();

    let stranger = verdict::<Admit>(&space, &refuse("cy", "agent/cy"));

    let refused = match stranger {
        Ok(Built::Answered((decided, _))) => decided.act.err().map(|refusal| refusal.code.0),
        Ok(Built::NotBuilt(_)) | Err(_) => None,
    };
    assert_eq!(refused, Some("not_custodian".to_owned()));
}

/// A take of a seat, an end of a hold and a send apply what falls due on their chain themselves,
/// and an act on a task applies nothing of it, whatever word it shares with them.
///
/// Scenario: a take of a seat and of a task, a release of a hold and of a task, and a report on a
/// task, as the driver reads what each applies (§8.1, step 4). What varies is the act.
///
/// Expected behavior:
/// - a take of a seat applies a take's, a release of a hold an end's;
/// - a take of a task, a release of a task and a report apply nothing.
#[test]
fn only_an_act_on_a_hold_applies_what_falls_due_on_its_chain() {
    use crate::kernel::due::Applies;
    use kernel::acts::{Releasing, Stated, Taking};
    let task = || kernel::shape::ledger::Id("task-1".to_owned());
    let seat = kernel::seats::take::Take {
        seat: kernel::shape::seats::Seat {
            space: kernel::shape::ledger::Space(kernel::shape::ledger::Name("kit".to_owned())),
            role: kernel::shape::ledger::Name("agent".to_owned()),
            point: kernel::shape::ledger::Name("ana".to_owned()),
        },
        incarnation: None,
    };
    let release = kernel::seats::end::Release {
        hold: kernel::shape::ledger::Id("hold-1".to_owned()),
    };
    let report = kernel::saying::on::Report {
        task: task(),
        completion: false,
    };

    let applied = [
        Stated::Take(Taking::Seat(seat)),
        Stated::Release(Releasing::Hold(release)),
        Stated::Take(Taking::Task(task())),
        Stated::Release(Releasing::Task(task())),
        Stated::Report(report),
    ]
    .map(|stated| Applies::of(&stated));

    assert_eq!(
        applied,
        [
            Applies::Take,
            Applies::End,
            Applies::Nothing,
            Applies::Nothing,
            Applies::Nothing
        ]
    );
}
