// SPDX-License-Identifier: Apache-2.0
//! The kit's `release` and `revoke` of a hold, its `assign` of a seat, a send's line and a cancel
//! of a set, in the kernel's words.

use kernel::acts::{Assigned, Releasing, Revoking, Stated};
use kernel::seats::end::{Release, Revoke};
use kernel::seats::offer::Assign;
use kernel::shape::ledger::{Id, Name, Space};
use kernel::shape::parties::Principal;
use kernel::shape::seats::Seat;
use serde_json::{Map, Value, json};

use super::made;
use crate::driver::Built;

/// Returns what the kernel's act of `step` states, or the words of what is not built.
pub(super) fn stated(step: &Value) -> Result<Stated, String> {
    let step: Map<String, Value> = step.as_object().cloned().unwrap_or_default();
    match made(&step, &Space(Name("kit".to_owned())), "act-1") {
        Built::Answered(made) => Ok(made.stated),
        Built::NotBuilt(what) => Err(what),
    }
}

/// A release and a revoke of a hold are spelled as the kernel's, and so is a release of a task.
///
/// Scenario: the kit's steps: bo, as `agent/bo`, releases `@hold2`; the owner revokes `@hold7`
/// on the ground `policy`; the owner revokes `@hold7` with no ground; and bo releases a task
/// (§3.3, rule 4; §7).
///
/// Expected behavior:
/// - the release is the kernel's release of the hold it names;
/// - the revoke is the kernel's revoke of the hold, with its ground;
/// - a revoke of a hold with no ground is not built, in words that say so;
/// - a release of a task is the kernel's release of the task it names (§4.4).
#[test]
fn a_release_and_a_revoke_of_a_hold_are_the_kernel_s_and_so_is_a_release_of_a_task() {
    let release = json!({"do": "act", "act": "release", "by": "bo", "as": "agent/bo",
                         "hold": "@hold2"});
    let revoke = json!({"do": "act", "act": "revoke", "by": "owner", "as": null,
                        "hold": "@hold7", "ground": "policy"});
    let groundless = json!({"do": "act", "act": "revoke", "by": "owner", "as": null,
                            "hold": "@hold7"});
    let task = json!({"do": "act", "act": "release", "by": "bo", "as": "agent/bo",
                      "task": "@task1"});

    assert_eq!(
        stated(&release),
        Ok(Stated::Release(Releasing::Hold(Release {
            hold: Id("@hold2".to_owned()),
        })))
    );
    assert_eq!(
        stated(&revoke),
        Ok(Stated::Revoke(Revoking::Hold(Revoke {
            hold: Id("@hold7".to_owned()),
            ground: Name("policy".to_owned()),
        })))
    );
    assert_eq!(
        stated(&groundless),
        Err("act revoke: a revoke of a hold with no `ground`".to_owned())
    );
    assert_eq!(
        stated(&task),
        Ok(Stated::Release(Releasing::Task(Id("@task1".to_owned()))))
    );
}

/// A release or a revoke of a hold that carries a key beyond its own is not built, in words that
/// name the key.
///
/// Scenario: bo, as `agent/bo`, releases `@hold2` stating a ground, which a release does not
/// take; and the owner revokes `@hold7` on the ground `policy`, stating a number of units, which
/// a revoke does not take (§3.3, rule 4; §7).
///
/// Expected behavior:
/// - the release is not built, in the words of the field `ground`;
/// - the revoke is not built, in the words of the field `units`.
#[test]
fn a_release_or_a_revoke_of_a_hold_with_a_key_beyond_its_own_is_not_built() {
    let release = json!({"do": "act", "act": "release", "by": "bo", "as": "agent/bo",
                         "hold": "@hold2", "ground": "policy"});
    let revoke = json!({"do": "act", "act": "revoke", "by": "owner", "as": null,
                        "hold": "@hold7", "ground": "policy", "units": 2});

    assert_eq!(
        stated(&release),
        Err("act release: the field `ground`".to_owned())
    );
    assert_eq!(
        stated(&revoke),
        Err("act revoke: the field `units`".to_owned())
    );
}

/// An assign of a seat is the kernel's, of the seat to the principal it names, and one that
/// carries a key beyond its own, or names no principal, is not built, in words that say which.
///
/// Scenario: the kit's steps: the owner assigns `agent/pool` to `r3`; the owner assigns
/// `agent/pool` to `r3` stating a number of units, which an assign does not take; and the owner
/// assigns `agent/pool` to no principal (§3.2, §7).
///
/// Expected behavior:
/// - the first is the kernel's assign of the seat `agent/pool` of the space to `r3`;
/// - the second is not built, in the words of the field `units`;
/// - the third is not built, as an assign of a seat to no principal.
#[test]
fn an_assign_of_a_seat_is_the_kernel_s_and_one_with_a_key_beyond_its_own_is_not_built() {
    let assign = json!({"do": "act", "act": "assign", "by": "owner", "as": null,
                        "seat": "agent/pool", "to": "r3"});
    let units = json!({"do": "act", "act": "assign", "by": "owner", "as": null,
                       "seat": "agent/pool", "to": "r3", "units": 2});
    let nobody = json!({"do": "act", "act": "assign", "by": "owner", "as": null,
                        "seat": "agent/pool"});

    assert_eq!(
        stated(&assign),
        Ok(Stated::Assign(Assigned::Seat(Assign {
            seat: Seat {
                space: Space(Name("kit".to_owned())),
                role: Name("agent".to_owned()),
                point: Name("pool".to_owned()),
            },
            to: Principal(Name("r3".to_owned())),
        })))
    );
    assert_eq!(
        stated(&units),
        Err("act assign: the field `units`".to_owned())
    );
    assert_eq!(
        stated(&nobody),
        Err("act assign: an assign of a seat to no principal".to_owned())
    );
}

/// A send's line, its `rest` and its default are spelled as the kernel's closing of its copies,
/// each by its default where the step states none, and a cancel of a set names the set.
///
/// Scenario: the kit's sends of two copies to `review/space` by cy as `agent/cy`, in rows: under
/// `{"k_of_n": 2}`; under `all` with `rest: detach` and the default `proceed`; under `majority`,
/// `none` and `one` with the default `escalate`; with `rest: detach` and no line; under
/// `{"k_of_n": -1}`; and under `all` with `rest: keep`; and cy's cancel of `@set1` (§4.7, §7).
///
/// Expected behavior:
/// - each line is the kernel's, `{"k_of_n": 2}` as `KOfN(2)`, with `cancel` and `stop` where the
///   step states neither;
/// - a `rest` with no line, a line that is no word or count, and a `rest` that is neither word are
///   not built, in words that name the field;
/// - the cancel is the kernel's cancel of the set it names.
#[test]
fn a_send_s_line_rest_and_default_are_the_kernel_s_and_a_cancel_of_a_set_names_it() {
    use kernel::acts::Canceling;
    use kernel::saying::send::Closing;
    use kernel::shape::saying::{ClosingRule, Rest, SetDefault};
    let send = |more: Value| {
        let mut step = json!({"do": "act", "act": "send", "by": "cy", "as": "agent/cy",
                              "to": "review/space", "content": "x", "copies": 2});
        if let (Some(step), Some(more)) = (step.as_object_mut(), more.as_object()) {
            step.extend(more.clone());
        }
        step
    };
    let closing = |step: &Value| match stated(step) {
        Ok(Stated::Send(spelled)) => Ok(spelled.set),
        Ok(other) => Err(format!("{other:?}")),
        Err(what) => Err(what),
    };
    let under = |line, rest, default| {
        Ok(Some(Closing {
            line,
            rest,
            default,
        }))
    };
    let cancel = json!({"do": "act", "act": "cancel", "by": "cy", "as": "agent/cy",
                        "set": "@set1"});

    assert_eq!(
        closing(&send(json!({"line": {"k_of_n": 2}}))),
        under(ClosingRule::KOfN(2), Rest::Cancel, SetDefault::Stop)
    );
    assert_eq!(
        closing(&send(
            json!({"line": "all", "rest": "detach", "default": "proceed"})
        )),
        under(ClosingRule::All, Rest::Detach, SetDefault::Proceed)
    );
    for (word, line) in [
        ("majority", ClosingRule::Majority),
        ("none", ClosingRule::None),
        ("one", ClosingRule::One),
    ] {
        assert_eq!(
            closing(&send(json!({"line": word, "default": "escalate"}))),
            under(line, Rest::Cancel, SetDefault::Escalate),
            "{word}"
        );
    }
    assert_eq!(
        closing(&send(json!({"rest": "detach"}))),
        Err("act send: the field `rest` with no line".to_owned())
    );
    assert_eq!(
        closing(&send(json!({"line": {"k_of_n": -1}}))),
        Err("act send: the line `{\"k_of_n\":-1}`".to_owned())
    );
    assert_eq!(
        closing(&send(json!({"line": "all", "rest": "keep"}))),
        Err("act send: the rest `\"keep\"`".to_owned())
    );
    assert_eq!(
        stated(&cancel),
        Ok(Stated::Cancel(Canceling::Set(Id("@set1".to_owned()))))
    );
}
