// SPDX-License-Identifier: Apache-2.0
//! The walk with a model that answers from a script of the lines a model gives: a step kept, a
//! step withdrawn where the kernel has not built it, a read left unread, a read answered once
//! and lost, and a difference that ends the walk.

use std::collections::{BTreeMap, VecDeque};

use kernel::shape::ledger::Id;
use replay::driver::Fault;
use replay::form::Vector;
use replay::replay::Replayed;
use replay::walk::checked::Laws;
use replay::walk::live::{Census, Ended, Model, Walked, walk};
use serde_json::{Value, json};

use crate::walk::{Planted, WALKS, judge, kernel_driver};

/// A model that gives the lines of its script in order, whatever it is told, and keeps what it
/// was told.
struct Script {
    lines: VecDeque<Value>,
    told: Vec<Value>,
}

impl Model for Script {
    fn say(&mut self, line: &Value) -> Result<(), Fault> {
        self.told.push(line.clone());
        Ok(())
    }

    fn hear(&mut self) -> Result<Value, Fault> {
        self.lines
            .pop_front()
            .ok_or_else(|| Fault("the script ran out".to_owned()))
    }
}

/// The head and the first `steps` lines of the walk recorded with `seed`.
fn lines(seed: u64, steps: usize) -> Vec<Value> {
    let text = WALKS
        .iter()
        .find(|(walked, _)| *walked == seed)
        .map_or("", |(_, text)| *text);
    text.lines()
        .take(steps + 1)
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Walks the script `lines` from `seed` with `judge`; returns the walk and what the model was
/// told.
fn walked(
    seed: u64,
    lines: Vec<Value>,
    judge: &mut impl FnMut(&Vector) -> Replayed,
) -> (Walked, Vec<Value>) {
    let mut script = Script {
        lines: lines.into(),
        told: Vec::new(),
    };
    let walked = walk(&mut script, judge, seed, 60).unwrap();
    (walked, script.told)
}

/// The kernel's driver with every standing read and the fold, as a run of walks replays.
fn against_the_kernel(vector: &Vector) -> Replayed {
    judge(kernel_driver(), Laws::default(), vector)
}

/// A step the kernel has not built is withdrawn and counted, and the walk goes on with the
/// model's next step.
///
/// Scenario: a model whose script gives the head of the walk recorded with the seed 15, its
/// first step, a pass of the courier as step 2, which the kernel has not built, then the walk's
/// own step 2, and the end (§8.2, §13).
///
/// Expected behavior:
/// - the model is told the walk, then that step 1 is kept, the courier withdrawn and step 2 kept;
/// - the walk ends with the head and the two steps kept, no difference, and a census of two steps
///   kept and one withdrawn, the courier.
#[test]
fn a_step_the_kernel_has_not_built_is_withdrawn_and_the_walk_goes_on() {
    let recorded = lines(15, 2);
    let courier = json!({"step": 2, "do": "courier", "expect": {"outcome": "ok", "entries": []}});
    let mut script = recorded.clone();
    script.insert(2, courier);
    script.push(json!({"end": true}));

    let (walk, told) = walked(15, script, &mut against_the_kernel);

    assert_eq!(
        told,
        [
            json!({"walk": {"seed": 15, "steps": 60}}),
            json!({"kept": true}),
            json!({"withdrawn": true}),
            json!({"kept": true}),
        ]
    );
    assert_eq!(
        walk,
        Walked {
            lines: recorded,
            ended: Ended::Walked,
            census: Census {
                kept: 2,
                withdrawn: BTreeMap::from([("courier".to_owned(), 1)]),
                unread: BTreeMap::new(),
                known: BTreeMap::new(),
            },
        }
    );
}

/// A read not built at the step that first states it is taken out of the step, named to the
/// model as unread, and counted.
///
/// Scenario: a model whose script gives the walk recorded with the seed 15, its step 2 stating
/// beside its own reads a read of `agent/k9`, a seat no party attends, which the kernel's driver
/// reads as no party it has built, then the end (§8.3, §13).
///
/// Expected behavior:
/// - the model is told that step 2 is kept, with the read of `agent/k9` unread;
/// - the step kept states no read of `agent/k9`, and the census counts one read unread.
#[test]
fn a_read_not_built_at_its_first_asking_is_left_unread_and_named_to_the_model() {
    let recorded = lines(15, 2);
    let mut script = recorded.clone();
    if let Some(Value::Array(reads)) = script
        .get_mut(2)
        .and_then(|line| line.pointer_mut("/expect/reads"))
    {
        reads.push(json!({"read": {"seat": "agent/k9"}, "answer": {"unattended": 0, "gated": 0, "vacant": true}}));
    }
    script.push(json!({"end": true}));

    let (walk, told) = walked(15, script, &mut against_the_kernel);

    assert_eq!(
        told.last(),
        Some(&json!({"kept": true, "unread": [{"seat": "agent/k9"}]}))
    );
    assert_eq!(walk.lines, recorded);
    assert_eq!(
        walk.census.unread,
        BTreeMap::from([(
            "read seat: a thing that no party attends to read".to_owned(),
            1
        )])
    );
}

/// Forgets the first hold the kernel made, as a state that lost it would hold.
fn forget_hold(space: &mut replay::kernel::Kernel) {
    space.state.facts.remove(&Id("hold-1".to_owned()));
}

/// A read answered at an earlier step and not built now is a difference, never a read left
/// unread.
///
/// Scenario: a model whose script gives the first 11 steps of the walk recorded with the seed 2,
/// whose step 2 is p4's take of `agent/k4`, `@hold1`, read at that step; the kernel's state that
/// step 11 leaves has lost that hold, so its read finds no party that attends it (§13).
///
/// Expected behavior:
/// - the walk differs at its line 12, step 11's read of `@hold1`, which was answered at step 2
///   and is now not built;
/// - the model is told the walk and ten steps kept, and nothing of step 11.
#[test]
fn a_read_answered_once_and_not_built_later_is_a_difference() {
    let (walk, told) = walked(2, lines(2, 11), &mut |vector| {
        replay::replay::vector(&mut Planted::state(11, forget_hold), vector)
    });

    assert_eq!(
        walk.ended,
        Ended::Differed {
            line: 12,
            at: "step 11 read {\"hold\": \"@hold1\"}".to_owned(),
            why: "the read was answered at step 2, and is now not built: read hold: a thing that no party attends to read".to_owned(),
        }
    );
    assert_eq!(told.len(), 11);
}

/// Hides every task from the space, as a store that forgot them would answer.
fn forget_tasks(space: &mut replay::kernel::Kernel) {
    space
        .state
        .facts
        .retain(|_, fact| !matches!(fact, kernel::shape::ledger::Fact::Task(_)));
}

/// A difference ends the walk at its step, with the observation and both answers, and the walk
/// asks the model nothing more.
///
/// Scenario: a model whose script gives the first 15 steps of the walk recorded with the seed 2,
/// whose step 15 is a send that the model refuses `repeat`; at that step the kernel is answered
/// from a space that has forgotten every task (§6.7).
///
/// Expected behavior:
/// - the walk differs at its line 16, step 15's outcome: the model observed `refused`, and the
///   kernel gave `admitted`;
/// - its lines are the head and the 15 steps, the last the one that differs;
/// - the model is told the walk and 14 steps kept, and nothing of step 15.
#[test]
fn a_difference_ends_the_walk_at_its_step_with_both_answers() {
    let (walk, told) = walked(2, lines(2, 15), &mut |vector| {
        judge(Planted::answers(15, forget_tasks), Laws::default(), vector)
    });

    assert_eq!(
        walk.ended,
        Ended::Differed {
            line: 16,
            at: "step 15 outcome".to_owned(),
            why: "expected \"refused\", got \"admitted\"".to_owned(),
        }
    );
    assert_eq!(walk.lines, lines(2, 15));
    assert_eq!(told.len(), 15);
}

/// A step kept before, which the kernel answers as not built on a later replay, is a difference
/// at that step, and is never withdrawn.
///
/// Scenario: a model whose script gives the head and the first two steps of the walk recorded
/// with the seed 15; a kernel that replays the vector of one step to its end, and the vector of
/// two steps out of scope at step 1, the step it kept before, where `a check` is not built (§13).
///
/// Expected behavior:
/// - the walk differs at its line 2, step 1: a step kept before is now not built;
/// - the model is told the walk and that step 1 is kept, and nothing of step 2.
#[test]
fn a_step_kept_before_and_not_built_on_a_later_replay_is_a_difference() {
    let (walk, told) = walked(15, lines(15, 2), &mut |vector| {
        if vector.steps.len() < 2 {
            Replayed::Passed { steps: 1 }
        } else {
            Replayed::OutOfScope {
                line: 2,
                at: "step 1".to_owned(),
                not_built: "a check".to_owned(),
            }
        }
    });

    assert_eq!(
        walk.ended,
        Ended::Differed {
            line: 2,
            at: "step 1".to_owned(),
            why: "an earlier step, kept before, is now not built: a check".to_owned(),
        }
    );
    assert_eq!(
        told,
        [
            json!({"walk": {"seed": 15, "steps": 60}}),
            json!({"kept": true})
        ]
    );
}

/// Each step of a space whose settings the kernel has not built is withdrawn, counted by the
/// setting.
///
/// Scenario: a model whose script gives the head of the walk recorded with the seed 15, with the
/// attribute the guards count by set to `team`, which the kernel's driver does not build (§6.7);
/// then the walk's first step, and the end.
///
/// Expected behavior:
/// - the model is told the walk, then that the step is withdrawn;
/// - the walk ends with its head alone, no difference, and one step withdrawn, by the setting.
#[test]
fn each_step_of_a_space_whose_settings_are_not_built_is_withdrawn() {
    let mut script = lines(15, 1);
    if let Some(settings) = script
        .first_mut()
        .and_then(|head| head.get_mut("settings"))
        .and_then(Value::as_object_mut)
    {
        settings.insert("attribute".to_owned(), json!("team"));
    }
    let head = script[0].clone();
    script.push(json!({"end": true}));

    let (walk, told) = walked(15, script, &mut against_the_kernel);

    assert_eq!(
        told,
        [
            json!({"walk": {"seed": 15, "steps": 60}}),
            json!({"withdrawn": true}),
        ]
    );
    assert_eq!(
        walk,
        Walked {
            lines: vec![head],
            ended: Ended::Walked,
            census: Census {
                kept: 0,
                withdrawn: BTreeMap::from([("new: the setting `attribute`".to_owned(), 1)]),
                unread: BTreeMap::new(),
                known: BTreeMap::new(),
            },
        }
    );
}

/// A step the model gives as a known difference is counted by its clause and withdrawn, and never
/// replayed.
///
/// Scenario: a model whose script gives the head of the walk recorded with the seed 15, its first
/// step, then in place of a step a known difference, a release that applies first what is due
/// on the fact it names, which the model does not (§8.1, step 4), then the walk's step 2, and
/// the end.
///
/// Expected behavior:
/// - the model is told the walk, then that step 1 is kept, the known step withdrawn and step 2
///   kept;
/// - the walk ends with the head and the two steps, no difference, and a census of two steps kept
///   and one known difference, by its clause.
#[test]
fn a_known_difference_is_counted_by_its_clause_and_never_replayed() {
    let recorded = lines(15, 2);
    let clause = "§8.1, step 4: a release applies first what is due on the fact it names";
    let mut script = recorded.clone();
    script.insert(2, json!({"known": clause}));
    script.push(json!({"end": true}));

    let (walk, told) = walked(15, script, &mut against_the_kernel);

    assert_eq!(
        told,
        [
            json!({"walk": {"seed": 15, "steps": 60}}),
            json!({"kept": true}),
            json!({"withdrawn": true}),
            json!({"kept": true}),
        ]
    );
    assert_eq!(
        walk,
        Walked {
            lines: recorded,
            ended: Ended::Walked,
            census: Census {
                kept: 2,
                withdrawn: BTreeMap::new(),
                unread: BTreeMap::new(),
                known: BTreeMap::from([(clause.to_owned(), 1)]),
            },
        }
    );
}
