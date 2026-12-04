// SPDX-License-Identifier: Apache-2.0
//! Hops against what follows the guards in a send's admission (§8.1): a clause of the charter
//! named for hops that gates on an approval, which is the gate's and no line, and the draw on a
//! budget, which comes after every guard.

use munus_kernel::acts::Stated;
use munus_kernel::saying::send::Send;
use munus_kernel::shape::ledger::{Amount, Meter};
use munus_kernel::shape::machine::{Refusal, Values};
use munus_kernel::shape::rules::{Clause, Effect, Gate, Layer, Modal, Reads, RolloutState};

use super::{budgeted_chain, chain, hops, under};
use crate::saying::acts::by;
use crate::talk::{line, name, scope};

/// A clause of the charter named for hops that gates a send on an approval is the gate's, beside
/// the line on hops: a send within the line waits at it, and one past the line is refused `hops`.
///
/// Scenario: a chain of four tasks under the line on hops at 4, and a clause of the charter named
/// `hops`, enforced, that reads nothing and gates a send on an approval; di sends to bo under `u3`,
/// opening a task of depth 4, and ana under `u4`, of depth 5 (§5, §6.2, §6.7, §8.1).
///
/// Expected behavior:
/// - di's send is admitted, and opens no task: it waits at its gate;
/// - ana's is refused `hops`.
#[test]
fn a_clause_named_for_hops_that_gates_waits_within_the_line_and_hops_refuses_past_it() {
    let mut world = chain(4, vec![line("hops")]);
    world.charter = vec![Clause {
        name: name("hops"),
        scope: scope(),
        layer: Layer::Charter,
        modal: Modal::Must,
        rollout: RolloutState::Enforce,
        reads: Reads::Nothing,
        effect: Effect::Gate(Gate::Approval(Vec::new())),
    }];

    let waits = by(&mut world, "di", Stated::Send(under(3, "bo", "within")));
    let past = by(&mut world, "ana", Stated::Send(under(4, "bo", "past")));

    assert!(matches!(waits, Ok(Ok(_))), "{waits:?}");
    assert_eq!(world.tasks().len(), 4);
    assert_eq!(past, Ok(Err(hops())));
}

/// The guards come before what a send's budget draws: a send under the fourth whose budget is more
/// than is left above it is refused `hops`, where the same under the third is refused
/// `over_budget`.
///
/// Scenario: a chain of four tasks under the line on hops at 4, whose first task carries 1 on
/// `money` and the others none of their own; ana sends to bo under `u4` with 2 on `money`, and di
/// sends to bo under `u3` with 2 on `money` (§1.5; §6.7; §8.1, the budget after the guards).
///
/// Expected behavior:
/// - ana's send is refused `hops`;
/// - di's is refused `over_budget`, with 1 left.
#[test]
fn the_guards_come_before_a_send_s_budget_draw() {
    let money = |amount: i64| vec![(Meter(name("money")), Amount(amount))];
    let mut world = budgeted_chain(4, vec![line("hops")], money(1));
    let drawing = |k: usize| Send {
        budget: money(2),
        ..under(k, "bo", "drawing")
    };

    let past = by(&mut world, "ana", Stated::Send(drawing(4)));
    let within = by(&mut world, "di", Stated::Send(drawing(3)));

    assert_eq!(past, Ok(Err(hops())));
    assert_eq!(
        within,
        Ok(Err(Refusal {
            code: name("over_budget"),
            rule: None,
            values: Values::Left(Amount(1)),
        }))
    );
}
