// SPDX-License-Identifier: Apache-2.0
//! The kit's `release` and `revoke` of a hold, and its `assign` of a seat, in the kernel's words.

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
fn stated(step: &Value) -> Result<Stated, String> {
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
