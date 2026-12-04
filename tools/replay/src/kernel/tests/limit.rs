// SPDX-License-Identifier: Apache-2.0
//! The rules a space answers once its owner set lines, and the window of the repeats guard they
//! give.

use kernel::rules::guards::{self, Guard};
use kernel::shape::ledger::{Name, Space, Time};
use kernel::shape::rules::{Bound, Gate, Layer, Line, Scope};
use serde_json::{Map, Value, json};

use super::after;

/// The owner's step that sets `lines`.
fn limit(lines: &Value) -> Value {
    json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "limit",
           "lines": lines})
}

/// The kit's space.
fn kit() -> Scope {
    Scope::Space(Space(Name("kit".to_owned())))
}

/// The rules a space answers are the grammar's lines it started with, then the clauses of the
/// charter its owner's limits put, which give the line of their guard, the window of the repeats
/// guard among them; a send that a step gates reads them too.
///
/// Scenario: a space made with no settings, in which the owner sets `hops` to 1, then `repeats` to
/// a length of 10; and a space in which the owner set nothing (§6.2, §6.7).
///
/// Expected behavior:
/// - the rules hold every grammar's clause the space started with, first and in order, then the
///   charter's clauses of `hops` and `repeats`;
/// - the line on hops they give is a count of 1, and the window of the repeats guard is 10
///   seconds, where with no limit it is the grammar's day;
/// - the rules of a gated send hold the charter's clauses before the clause that gates.
#[test]
fn the_rules_are_the_grammar_s_lines_then_the_owner_s_which_give_their_guard_s_line() {
    let limited = after(
        &Map::new(),
        &[limit(&json!({"hops": 1})), limit(&json!({"repeats": 10}))],
    );
    let plain = after(&Map::new(), &[]);

    let rules = limited.rules(&kit());
    let gating = limited.gating(Gate::Approval(Vec::new()));

    let started = limited.start.clauses();
    assert_eq!(rules.get(..started.len()), Some(started.as_slice()));
    assert_eq!(
        rules.get(started.len()..).map(|owners| owners
            .iter()
            .map(|clause| (clause.name.0.as_str(), &clause.layer))
            .collect::<Vec<_>>()),
        Some(vec![
            ("hops", &Layer::Charter),
            ("repeats", &Layer::Charter)
        ])
    );
    assert_eq!(
        guards::line(&rules, Guard::Hops),
        Ok(Some(&Line {
            bound: Bound::Count(1)
        }))
    );
    assert_eq!(
        (limited.repeats(), plain.repeats()),
        (Some(Time(10)), Some(Time(86_400)))
    );
    assert_eq!(gating.get(..rules.len()), Some(rules.as_slice()));
}
