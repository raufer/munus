// SPDX-License-Identifier: Apache-2.0
//! Meters (§1.5): the two built in, a declared one, who records a cost, and that an amount on
//! one meter moves nothing on another.

use munus_kernel::ledger::meter::{self, By, Refused};
use munus_kernel::shape::ledger::Amount;
use munus_kernel::shape::parties::Party;

use crate::ledger::budgets::{Budgets, meter as named};
use crate::talk::seat;

/// The two meters built in may be named with nothing declared, and not declared; any other
/// only once it is declared.
///
/// Scenario: `money`, `tokens` and `minutes`, each named by a budget where the space declares
/// no meter, `minutes` again where the space declares it, and each offered to a declaration
/// (§1.5, §6.6).
///
/// Expected behavior:
/// - `money` and `tokens` may be named with nothing declared, and their declaration is refused
///   `built_in`;
/// - `minutes` is refused `undeclared_meter` until it is declared, and may then be named, and
///   be declared.
#[test]
fn the_two_meters_built_in_need_no_declaration_and_any_other_does() {
    let recorders: Vec<Party> = Vec::new();

    for built_in in ["money", "tokens"] {
        assert_eq!(meter::named(&named(built_in), None), Ok(()), "{built_in}");
        assert_eq!(
            meter::declarable(&named(built_in)).map_err(Refused::code),
            Err("built_in")
        );
    }
    assert_eq!(
        meter::named(&named("minutes"), None).map_err(Refused::code),
        Err("undeclared_meter")
    );
    assert_eq!(meter::named(&named("minutes"), Some(&recorders)), Ok(()));
    assert_eq!(meter::declarable(&named("minutes")), Ok(()));
}

/// A cost is recorded by a party that held custody of its task, else by a party the meter
/// names, and by nobody else; and never below 0.
///
/// Scenario: a cost made as `agent/bo`, which held custody of the task, and also named by the
/// meter; as `agent/cy`, named by the meter alone; and as `agent/di`, which is neither; then
/// amounts of -1, 0 and a great amount (§1.5).
///
/// Expected behavior:
/// - bo records it as its custodian, cy as a witness, and di is refused `no_power`;
/// - -1 is refused `negative_cost`; 0 and the great amount are recorded, never refused for
///   their size.
#[test]
fn a_cost_is_recorded_by_a_custodian_or_a_party_the_meter_names_and_never_below_zero() {
    let (bo, cy, di) = (
        Party::Seat(seat("agent", "bo")),
        Party::Seat(seat("agent", "cy")),
        Party::Seat(seat("agent", "di")),
    );
    let held = [bo.clone()];
    let recorders = [bo.clone(), cy.clone()];

    assert_eq!(meter::recorder(&bo, &held, &recorders), Ok(By::Custodian));
    assert_eq!(meter::recorder(&cy, &held, &recorders), Ok(By::Witness));
    assert_eq!(
        meter::recorder(&di, &held, &recorders).map_err(Refused::code),
        Err("no_power")
    );
    assert_eq!(
        meter::spent(Amount(-1)).map_err(Refused::code),
        Err("negative_cost")
    );
    assert_eq!(meter::spent(Amount(0)), Ok(()));
    assert_eq!(meter::spent(Amount(i64::MAX)), Ok(()));
}

/// Nothing converts one meter into another: a cost on one meter moves no budget on another.
///
/// Scenario: R carrying 5 on `money` and 5 on `tokens`, and C drawn on it with 5 on each; a
/// cost of 9 on `tokens` against C (§1.5).
///
/// Expected behavior:
/// - the cost records an overrun at C, on `tokens`, and nowhere else;
/// - what is allotted and used on `money` under R and under C is as before the cost, with no
///   overrun there.
#[test]
fn a_cost_on_one_meter_moves_no_budget_on_another() {
    let mut space = Budgets::default();
    space
        .open(&["R"], None, &[("money", 5), ("tokens", 5)])
        .unwrap();
    space
        .open(&["C"], Some("R"), &[("money", 5), ("tokens", 5)])
        .unwrap();
    let money = |space: &Budgets| {
        ["R", "C"].map(|carrier| {
            space
                .kept(carrier, &named("money"))
                .map(|carried| (carried.allotted, carried.used, carried.overrun))
        })
    };
    let before = money(&space);

    let overruns = space.cost("C", "tokens", 9);

    assert_eq!(
        overruns.iter().map(|id| id.0.as_str()).collect::<Vec<_>>(),
        ["C"]
    );
    assert_eq!(money(&space), before);
}
