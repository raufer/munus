// SPDX-License-Identifier: Apache-2.0
//! The driver's answers about gated acts: the act by its id, the repeats guard's count of the
//! messages that wait at their gates, and the rules a step that states a gate is answered with.

use kernel::project::Project;
use kernel::shape::act::{Act, Gated};
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Digest, Grouped, Id, Measure, Name, Space, Time};
use kernel::shape::parties::{Party, Principal};
use kernel::shape::rules::{Gate, Layer, RolloutState, Scope};
use kernel::shape::seats::Seat;
use serde_json::{Value, json};

use crate::driver::Built;
use crate::form::Query;
use crate::kernel::answer::{Handed, answer};
use crate::kernel::tests::{after, unlined};
use crate::kernel::{Kernel, Seeing, read};

/// Returns the seat of `role` at `point`, in the kit's space.
fn seat(role: &str, point: &str) -> Seat {
    Seat {
        space: Space(Name("kit".to_owned())),
        role: Name(role.to_owned()),
        point: Name(point.to_owned()),
    }
}

/// A space whose guards have no line but repeats, in which ana and bo took their agent's seats and
/// ana sent `x` to bo, which a rule gates on an approval: the gated act `gated act-1` waits.
fn waiting() -> Kernel {
    after(
        &unlined(),
        &[
            json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
            json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
            json!({"do": "act", "act": "take", "by": "bo", "as": null, "seat": "agent/bo"}),
            json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/bo", "content": "x", "gate": "approval"}),
        ],
    )
}

/// Returns the driver's answer to `question` over `space`.
fn answered(space: &Kernel, question: &Question) -> Answers {
    let mut into = Answers::default();
    answer(space, &mut Handed::new(), question, &mut into).unwrap();
    into
}

/// The group of the repeats guard of ana's messages of `x` to bo, about nothing, at `now`.
fn group(now: u64) -> (Measure, Vec<Grouped>, Time) {
    (
        Measure {
            name: Name("repeats".to_owned()),
        },
        vec![
            Grouped::Party(Party::Seat(seat("agent", "ana"))),
            Grouped::Party(Party::Seat(seat("agent", "bo"))),
            Grouped::Digest(Digest(crate::names::canonical(&json!("x")))),
            Grouped::About(None),
        ],
        Time(now),
    )
}

/// A message that waits at its gate counts for the repeats guard from its admission, within the
/// window, and the count besides it leaves it out.
///
/// Scenario: in the space where ana's send of `x` to bo waits at its gate as `gated act-1`,
/// admitted at 0, the driver counts ana's group of the repeats guard to bo at 0 and a day later,
/// and at 0 besides `gated act-1` and besides another id (§6.7: a message counts while it waits
/// at its gate; §5: the repeats guard leaves the act itself out).
///
/// Expected behavior:
/// - at 0 the count is 1, and a day later, at the window's length, it is 0;
/// - besides `gated act-1` the count is 0, and besides any other id it is 1.
#[test]
fn a_message_waiting_at_its_gate_counts_for_repeats_and_the_count_besides_it_leaves_it_out() {
    let space = waiting();
    let id = Id("gated act-1".to_owned());
    let count = |now: u64| *answered(&space, &Question::Measure(group(now)))
        .get::<kind::Measure>(&group(now))
        .unwrap();
    let besides = |id: &Id| {
        let (measure, grouped, now) = group(0);
        let key = (measure, grouped, now, id.clone());
        *answered(&space, &Question::Without(key.clone()))
            .get::<kind::Without>(&key)
            .unwrap()
    };

    assert_eq!((count(0), count(86_400)), (1, 0));
    assert_eq!((besides(&id), besides(&Id("gated act-9".to_owned()))), (0, 1));
}

/// A gated act is answered by the id the plane made for it, and read by its author as the seat it
/// acted as.
///
/// Scenario: in the space where ana's send of `x` to bo waits at its gate as `gated act-1`, the
/// driver answers the gated act `gated act-1` and `gated act-9`, which no act made, and reads
/// `gated act-1` (§5, §8.3).
///
/// Expected behavior:
/// - `gated act-1` is the act that waits, and `gated act-9` is none;
/// - its read is its state, `waiting`, its expiry a day after its admission, and no set.
#[test]
fn a_gated_act_is_answered_by_its_id_and_read_by_its_author() {
    let space = waiting();
    let id = Id("gated act-1".to_owned());
    let missing = Id("gated act-9".to_owned());

    let found = answered(&space, &Question::Gated(id.clone()));
    let none = answered(&space, &Question::Gated(missing.clone()));
    let seen = read(
        &Seeing::<Project>::new(&space),
        &Query::Gated(Value::String(id.0.clone())),
    );

    let Some(Some(Gated::Waiting(waiting))) = found.get::<kind::Gated>(&id) else {
        panic!("no gated act waits: {found:?}");
    };
    assert_eq!(waiting.id, id);
    assert_eq!(none.get::<kind::Gated>(&missing), Some(&None));
    assert_eq!(
        seen,
        Ok(Built::Answered(
            json!({"state": "waiting", "expires": 86_400, "after": null})
        ))
    );
}

/// A step that states a gate starts from a table in which the rules that may match a send are
/// answered: the lines in force, and one enforced clause of the charter that gates so.
///
/// Scenario: the space where ana's send waits; the step's gate is an approval by cy, and then the
/// step states none (§5: an act waits because a rule says so, and the kit states what a rule
/// decided).
///
/// Expected behavior:
/// - with the gate, the table answers the rules of a send in the space: the lines in force as the
///   space started, then the charter's clause `gate`, enforced, gating on an approval by cy;
/// - with none, the table answers nothing.
#[test]
fn a_step_that_states_a_gate_is_answered_with_one_charter_s_clause_that_gates_so() {
    let space = waiting();
    let key = (Scope::Space(Space(Name("kit".to_owned()))), Act::Send);
    let gate = Gate::Approval(vec![Principal(Name("cy".to_owned()))]);

    let ruled = super::ruled(&space, Some(gate.clone()));
    let clauses = ruled.get::<kind::Rules>(&key).unwrap();

    let (charter, lines) = clauses.split_last().unwrap();
    assert_eq!(lines, space.start.clauses().as_slice());
    assert_eq!(charter.name.0, "gate");
    assert_eq!(
        (charter.layer, charter.rollout, charter.gate.clone()),
        (Layer::Charter, RolloutState::Enforce, Some(gate))
    );
    assert_eq!(super::ruled(&space, None), Answers::default());
}
