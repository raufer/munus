// SPDX-License-Identifier: Apache-2.0
//! The space's setting as the kernel's `Rules` question takes it: each line that stands is one
//! clause of the grammar, reading the line at its bound; and the window a count is read over, the
//! line in force of the repeats guard.

use kernel::shape::ledger::{Name, Space, Time, Window};
use kernel::shape::parties::Principal;
use kernel::shape::rules::{Bound, Clause, Effect, Layer, Line, Modal, Reads, RolloutState, Scope};

use super::{Setting, Standing, window};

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

/// The repeats guard's line in force is the window a count is read over: the owner's where one is
/// set, else the setting's; none where the guard has no line.
///
/// Scenario: a space `work`, owned by `owner`, whose setting holds the repeats guard at a length
/// of 86,400 seconds and the rate at 30 over 3,600 seconds (§6.2, §6.7); the window read from its
/// clauses; from them and a clause of the charter on repeats at a length of 10; and from the rate's
/// clause alone.
///
/// Expected behavior:
/// - the setting's clauses give a rolling window of 86,400 seconds;
/// - with the charter's clause, a rolling window of 10 seconds;
/// - the rate's clause alone gives none.
#[test]
fn the_repeats_line_in_force_gives_a_count_its_window() {
    let name = |text: &str| Name(text.to_owned());
    let setting = Setting {
        space: Space(name("work")),
        owner: Principal(name("owner")),
        standing: vec![
            Standing {
                guard: name("repeats"),
                line: Line {
                    bound: Bound::Length(Time(86_400)),
                },
            },
            Standing {
                guard: name("rate"),
                line: Line {
                    bound: Bound::PerWindow {
                        count: 30,
                        window: Time(3_600),
                    },
                },
            },
        ],
    };
    let clauses = setting.clauses();
    let owners = Clause {
        layer: Layer::Charter,
        reads: Reads::Line(Line {
            bound: Bound::Length(Time(10)),
        }),
        ..clauses[0].clone()
    };
    let mut limited = clauses.clone();
    limited.push(owners);

    assert_eq!(
        (
            window(&clauses),
            window(&limited),
            window(clauses.get(1..).unwrap_or_default())
        ),
        (
            Ok(Some(Window::Rolling(Time(86_400)))),
            Ok(Some(Window::Rolling(Time(10)))),
            Ok(None)
        )
    );
}
