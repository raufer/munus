// SPDX-License-Identifier: Apache-2.0
//! The kit's `rule` that declares `limit`, in the kernel's words.

use kernel::acts::Stated;
use kernel::acts::rule::{Limited, Rule};
use kernel::shape::ledger::Name;
use kernel::shape::rules::{Bound, Line};
use serde_json::{Value, json};

use super::super::tests::stated;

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
/// Expected behavior:
/// - `turns` and `spend on wakes` are not built, naming the line no admission reads;
/// - `hops` at a list is not built, naming the line and its value;
/// - `lines` as a list is not built, naming `lines`;
/// - the limit with a `name` is not built, naming the field.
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

/// A limit whose first name of no line is the model's `task deadline`, or nearest to it in the
/// model's list, is not built, where the model and the kernel would answer apart; an unknown name
/// before it is given unread, as the kernel and the model refuse the first alike.
///
/// Scenario: the owner sets `task deadline` to 100; `task deadlin` to 100; and `hopz` to 1, then
/// `task deadline` to 100 (§6.7 lists no `task deadline`; the model's list does).
///
/// Expected behavior:
/// - the first two are not built, naming the line and the model's `task deadline`;
/// - the third is the kernel's limit of `hopz` then `task deadline`, both unread.
#[test]
fn a_limit_first_naming_the_model_s_task_deadline_or_a_name_near_it_is_not_built() {
    let said = |name: &str| {
        format!(
            "act rule: the line `{name}`, which the model's list holds as `task deadline` and §6.7 does not"
        )
    };

    assert_eq!(
        (
            stated(&limit(&json!({"task deadline": 100}))),
            stated(&limit(&json!({"task deadlin": 100})))
        ),
        (Err(said("task deadline")), Err(said("task deadlin")))
    );
    assert_eq!(
        stated(&limit(&json!({"hopz": 1, "task deadline": 100}))),
        Ok(Stated::Rule(Rule::Limit {
            lines: vec![
                Limited::Unread(Name("hopz".to_owned())),
                Limited::Unread(Name("task deadline".to_owned()))
            ]
        }))
    );
}
