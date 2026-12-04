// SPDX-License-Identifier: Apache-2.0
//! The space's setting as the kernel's `Rules` question takes it: each line that stands is one
//! clause of the grammar, reading the line at its bound.

use kernel::shape::ledger::{Name, Space};
use kernel::shape::parties::Principal;
use kernel::shape::rules::{Bound, Clause, Effect, Layer, Line, Modal, Reads, RolloutState, Scope};

use super::{Setting, Standing};

/// A line on hops stands as its one clause of the grammar, at the bound it was given.
///
/// Scenario: a space `work`, owned by `owner`, whose setting holds the line on hops at 1 alone
/// (§6.7); its clauses read.
///
/// Expected behavior:
/// - the clauses are exactly one: `hops`, of the space, the grammar's, `must not`, enforced,
///   reading a count of 1, refusing.
#[test]
fn a_line_on_hops_stands_as_its_one_clause_at_its_bound() {
    let name = |text: &str| Name(text.to_owned());
    let space = Space(name("work"));
    let line = Line {
        bound: Bound::Count(1),
    };
    let setting = Setting {
        space: space.clone(),
        owner: Principal(name("owner")),
        standing: vec![Standing {
            guard: name("hops"),
            line: line.clone(),
        }],
    };

    assert_eq!(
        setting.clauses(),
        [Clause {
            name: name("hops"),
            scope: Scope::Space(space),
            layer: Layer::Grammar,
            modal: Modal::MustNot,
            rollout: RolloutState::Enforce,
            reads: Reads::Line(line),
            effect: Effect::Refuse,
        }]
    );
}
