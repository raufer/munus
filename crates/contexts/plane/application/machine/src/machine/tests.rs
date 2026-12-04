// SPDX-License-Identifier: Apache-2.0
//! The space's setting as the kernel's `Rules` question takes it: each line that stands is one
//! clause of the grammar, reading the line at its bound; and the window a count is read over.

use kernel::shape::ledger::{Measure, Name, Space, Time, Window};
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

/// The repeats guard's line is the one window a count is read over; the rate's line, a count over
/// a window of its own, gives none until the rate is built.
///
/// Scenario: a space `work`, owned by `owner`, whose setting holds the repeats guard at a length
/// of 86,400 seconds and the rate at 30 over 3,600 seconds (§6.2, §6.7); the window of each
/// measure read.
///
/// Expected behavior:
/// - `repeats` is read over a rolling window of 86,400 seconds;
/// - `rate` is read over no window.
#[test]
fn the_repeats_line_alone_gives_a_count_its_window() {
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
    let window = |measure: &str| {
        setting.window(&Measure {
            name: name(measure),
        })
    };

    assert_eq!(
        (window("repeats"), window("rate")),
        (Some(Window::Rolling(Time(86_400))), None)
    );
}
