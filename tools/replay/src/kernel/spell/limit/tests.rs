// SPDX-License-Identifier: Apache-2.0
//! The kit's `rule` that declares `limit`, in the kernel's words.

use kernel::acts::Stated;
use kernel::acts::rule::{Limited, Rule};
use kernel::shape::ledger::{Name, Space};
use kernel::shape::rules::{Bound, Line};
use serde_json::{Map, Value, json};

use super::super::made;
use crate::driver::Built;

/// Returns what the kernel's act of `step` states, or the words of what is not built.
fn stated(step: &Value) -> Result<Stated, String> {
    let step: Map<String, Value> = step.as_object().cloned().unwrap_or_default();
    match made(&step, &Space(Name("kit".to_owned())), "act-1") {
        Built::Answered(made) => Ok(made.stated),
        Built::NotBuilt(what) => Err(what),
    }
}

/// The owner's step that declares `limit` with `lines`.
fn limit(lines: &Value) -> Value {
    json!({"do": "act", "act": "rule", "by": "owner", "declares": "limit", "lines": lines,
           "as": null})
}

/// A line named `name` set to a count of `count`.
fn counted(name: &str, count: u32) -> Limited {
    Limited::Line {
        name: Name(name.to_owned()),
        line: Line {
            bound: Bound::Count(count),
        },
    }
}

/// A limit is spelled as the kernel's, each line at its bound in the order the kit names them, and
/// a name that is no line of §6.7 is given unread.
///
/// Scenario: the kit's steps: the owner sets `unattended` to 1 and `gated` to 1, as its own vectors
/// do; and sets `hops` to 1 and `hopz` to 2 (§6.7, §8.1).
///
/// Expected behavior:
/// - the first is the kernel's limit of `unattended` then `gated`, each a count of 1;
/// - the second names `hops` at 1, then `hopz` unread.
#[test]
fn a_limit_is_the_kernel_s_in_the_order_named_and_a_name_of_no_line_is_given_unread() {
    let kit = limit(&json!({"unattended": 1, "gated": 1}));
    let misnamed = limit(&json!({"hops": 1, "hopz": 2}));

    assert_eq!(
        stated(&kit),
        Ok(Stated::Rule(Rule::Limit {
            lines: vec![counted("unattended", 1), counted("gated", 1)]
        }))
    );
    assert_eq!(
        stated(&misnamed),
        Ok(Stated::Rule(Rule::Limit {
            lines: vec![counted("hops", 1), Limited::Unread(Name("hopz".to_owned()))]
        }))
    );
}

/// A limit of a line no admission reads, of a value of another shape than its line's, of `lines`
/// that are no object, or with a field beyond its own is not built, in words that say which.
///
/// Scenario: the kit's steps: the owner sets `turns` to 10, as three of its vectors do; `spend on
/// wakes`, as one does; `hops` to `[1, 2]`; `lines` to a list; and a limit that also states a
/// `name` (§6.7, §8.2).
///
/// Expected behavior: each is not built, naming the line, its value, `lines` or the field.
#[test]
fn a_limit_of_a_line_no_admission_reads_or_of_another_shape_is_not_built() {
    let wakes = limit(&json!({"spend on wakes": {"per_send": {"money": 1}}}));
    let mut named = limit(&json!({"hops": 1}));
    named["name"] = json!("x");

    assert_eq!(
        (
            stated(&limit(&json!({"turns": 10}))),
            stated(&wakes),
            stated(&limit(&json!({"hops": [1, 2]}))),
            stated(&limit(&json!([1]))),
            stated(&named)
        ),
        (
            Err("act rule: the line `turns`, which no admission reads".to_owned()),
            Err("act rule: the line `spend on wakes`, which no admission reads".to_owned()),
            Err("act rule: the line `hops` at `[1,2]`".to_owned()),
            Err("act rule: a limit whose `lines` is no object".to_owned()),
            Err("act rule: the field `name`".to_owned())
        )
    );
}
