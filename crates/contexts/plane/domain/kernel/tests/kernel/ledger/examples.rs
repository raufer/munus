// SPDX-License-Identifier: Apache-2.0
//! The rows of §1.5's table of examples, which the reference model generated, each moved by the
//! ledger's own functions: what is given, what is refused, what is left and where an overrun is
//! recorded.

use munus_kernel::ledger::budget::Refused;
use munus_kernel::ledger::meter;
use munus_kernel::shape::ledger::{Amount, Id};

use crate::ledger::budgets::{Budgets, meter as named};

/// What one row comes to: its refusal, what R has left on `money`, whether R is overrun, where
/// the row's act records an overrun, and the amount each task it opens carries.
#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    refused: Option<&'static str>,
    left: i64,
    overrun: bool,
    overruns: Vec<String>,
    carries: Vec<i64>,
}

/// One row: what stands before and the act, how the ledger's functions come to it, and what the
/// table says.
type Row = (&'static str, fn() -> Outcome, Outcome);

/// R, carrying `amount` on `money`, with nothing used.
fn r(amount: i64) -> Budgets {
    let mut space = Budgets::default();
    space.open(&["R"], None, &[("money", amount)]).unwrap();
    space
}

/// R carrying 10, with a plan holding 6 and a cost of 5 against R, which overran it.
fn overrun() -> Budgets {
    let mut space = r(10);
    space.hold("P", Some("R"), &[("money", 6)], 1).unwrap();
    space.cost("R", "money", 5);
    space
}

/// The outcome of a row, with `refused` its act's refusal, `overruns` the carriers at which its
/// act recorded one, and `opened` the tasks it opened, read on the meter `on`.
fn outcome(
    space: &Budgets,
    refused: Result<(), Refused>,
    overruns: Vec<Id>,
    opened: &[&str],
    on: &str,
) -> Outcome {
    Outcome {
        refused: refused.err().map(Refused::code),
        left: space.left("R", "money").unwrap(),
        overrun: space.kept("R", &named("money")).unwrap().overrun,
        overruns: overruns.into_iter().map(|carrier| carrier.0).collect(),
        carries: opened
            .iter()
            .filter_map(|task| space.kept(task, &named(on)))
            .map(|carried| carried.budget.amount.0)
            .collect(),
    }
}

/// What a row comes to where its act refuses nothing, records no overrun and leaves R within
/// its budget.
fn given(left: i64, carries: &[i64]) -> Outcome {
    Outcome {
        refused: None,
        left,
        overrun: false,
        overruns: Vec::new(),
        carries: carries.to_vec(),
    }
}

/// The same, with R overrun and overruns recorded by the act at `overruns`.
fn overran(left: i64, overruns: &[&str], carries: &[i64]) -> Outcome {
    Outcome {
        overrun: true,
        overruns: overruns
            .iter()
            .map(|carrier| (*carrier).to_owned())
            .collect(),
        ..given(left, carries)
    }
}

/// A row whose act is refused with `code`, leaving R within its budget with `left`.
fn refused(code: &'static str, left: i64) -> Outcome {
    Outcome {
        refused: Some(code),
        ..given(left, &[])
    }
}

/// bo, in R's turn, sends to `opens` with `each` on `money`, R carrying 10.
fn send(opens: &[&str], each: i64) -> Outcome {
    let mut space = r(10);
    let came = space.open(opens, Some("R"), &[("money", each)]);
    outcome(&space, came, Vec::new(), opens, "money")
}

/// R carrying 10 and a plan of 1 address holding 6.
fn plan() -> Outcome {
    let mut space = r(10);
    let came = space.hold("P", Some("R"), &[("money", 6)], 1);
    outcome(&space, came, Vec::new(), &[], "money")
}

/// The plan holds 6: a cost of 5 against R.
fn cost_past_the_plan() -> Outcome {
    let mut space = r(10);
    space.hold("P", Some("R"), &[("money", 6)], 1).unwrap();
    let overruns = space.cost("R", "money", 5);
    outcome(&space, Ok(()), overruns, &[], "money")
}

/// R overrun and the plan holding 6: the plan's apply.
fn apply_after_the_overrun() -> Outcome {
    let mut space = overrun();
    space.pass("P", &["T"], "money", 6);
    outcome(&space, Ok(()), Vec::new(), &["T"], "money")
}

/// R overrun: a send of `amount` on `on`.
fn send_after_the_overrun(on: &str, amount: i64) -> Outcome {
    let mut space = overrun();
    let came = space.open(&["C"], Some("R"), &[(on, amount)]);
    outcome(&space, came, Vec::new(), &["C"], on)
}

/// R carrying 10 and C given 6, then the costs `costs` against R, then C's end where `ends`.
fn costs_against_r(costs: &[i64], ends: Option<&str>) -> Outcome {
    let mut space = r(10);
    space.open(&["C"], Some("R"), &[("money", 6)]).unwrap();
    let mut overruns = Vec::new();
    for amount in costs {
        overruns.extend(space.cost("R", "money", *amount));
    }
    if let Some(ended) = ends {
        overruns = space.end(ended);
    }
    outcome(&space, Ok(()), overruns, &[], "money")
}

/// Any: a cost of -1.
fn negative_cost() -> Outcome {
    let space = r(10);
    Outcome {
        refused: meter::spent(Amount(-1)).err().map(meter::Refused::code),
        ..outcome(&space, Ok(()), Vec::new(), &[], "money")
    }
}

/// R carrying `amount`, C (5) ended, then D given `d` where it is given: a late cost of `cost`
/// against C.
fn late_cost(amount: i64, d: Option<i64>, cost: i64) -> Outcome {
    let mut space = r(amount);
    space.open(&["C"], Some("R"), &[("money", 5)]).unwrap();
    space.end("C");
    if let Some(given) = d {
        space.open(&["D"], Some("R"), &[("money", given)]).unwrap();
    }
    let overruns = space.cost("C", "money", cost);
    outcome(&space, Ok(()), overruns, &[], "money")
}

/// R carrying 10, C (6) under it, and below C the sends of `below`, each a carrier, what it is
/// drawn under and its amount, a gated one held where its name begins `P`; then the ends of
/// `ends`, in order.
fn ends_below(below: &[(&str, &str, i64)], ends: &[&str]) -> Outcome {
    let mut space = r(10);
    space.open(&["C"], Some("R"), &[("money", 6)]).unwrap();
    for (carrier, under, amount) in below {
        if carrier.starts_with('P') {
            space
                .hold(carrier, Some(under), &[("money", *amount)], 1)
                .unwrap();
        } else {
            space
                .open(&[carrier], Some(under), &[("money", *amount)])
                .unwrap();
        }
    }
    let mut overruns = Vec::new();
    for carrier in ends {
        overruns.extend(space.end(carrier));
    }
    outcome(&space, Ok(()), overruns, &[], "money")
}

/// The rows of the table whose act draws, holds, gives or records a first cost.
fn drawn() -> Vec<Row> {
    vec![
        ("a budget of 10", || send(&["C"], 10), given(0, &[10])),
        (
            "a budget of 11",
            || send(&["C"], 11),
            refused("over_budget", 10),
        ),
        (
            "3 copies, 4 each",
            || send(&["C1", "C2", "C3"], 4),
            refused("over_budget", 10),
        ),
        (
            "3 copies, 3 each",
            || send(&["C1", "C2", "C3"], 3),
            given(1, &[3, 3, 3]),
        ),
        (
            "a selection of 2, 5 each",
            || send(&["S1", "S2"], 5),
            given(0, &[5, 5]),
        ),
        ("a plan of 1 address, 6", plan, given(4, &[])),
        (
            "the plan holds 6: a cost of 5",
            cost_past_the_plan,
            overran(-1, &["R"], &[]),
        ),
        (
            "R overrun: the plan's apply",
            apply_after_the_overrun,
            overran(-1, &[], &[6]),
        ),
        (
            "R overrun: a send of 0",
            || send_after_the_overrun("money", 0),
            Outcome {
                overrun: true,
                ..refused("overrun", -1)
            },
        ),
        (
            "R overrun: 3 on tokens",
            || send_after_the_overrun("tokens", 3),
            overran(-1, &[], &[3]),
        ),
        (
            "C given 6: a cost of 4",
            || costs_against_r(&[4], None),
            given(0, &[]),
        ),
    ]
}

/// The rows of the table whose act records costs past a budget or ends a task.
fn moved() -> Vec<Row> {
    vec![
        (
            "then 1, then 1",
            || costs_against_r(&[4, 1, 1], None),
            overran(-2, &["R"], &[]),
        ),
        (
            "then C ends",
            || costs_against_r(&[4, 1, 1], Some("C")),
            overran(4, &[], &[]),
        ),
        (
            "any: a cost of -1",
            negative_cost,
            refused("negative_cost", 10),
        ),
        (
            "C (5) ended, D (5): late 3",
            || late_cost(5, Some(5), 3),
            overran(-3, &["R"], &[]),
        ),
        (
            "C (5) ended: late 7",
            || late_cost(10, None, 7),
            Outcome {
                overruns: vec!["C".to_owned()],
                ..given(3, &[])
            },
        ),
        (
            "C (6) gave G 4: C ends",
            || ends_below(&[("G", "C", 4)], &["C"]),
            given(6, &[]),
        ),
        (
            "C (6) holds 6: C ends",
            || ends_below(&[("P", "C", 6)], &["C"]),
            given(4, &[]),
        ),
        (
            "G 5, H 4: G ends, then C",
            || ends_below(&[("G", "C", 5), ("H", "G", 4)], &["G", "C"]),
            given(6, &[]),
        ),
    ]
}

/// Each row of §1.5's table of examples comes to what the table says, but the two that only a
/// decider of another section reaches.
///
/// Scenario: the rows of §1.5's table of examples, as the reference model generated them, on the
/// meter `money` but where a row names `tokens`; R a task carrying a budget, whose holder sends
/// in R's turn, so that each send draws on R, and each cost is recorded by a party that held
/// custody of its task. What varies is the row: what stands before, and the act. The row of an
/// ask that states a budget (`budget_without_task`, an ask's check) and the row of a send naming
/// a turn whose task its author released (`not_custodian`, a check of custody) are a decider's of
/// saying and owing, and are not here.
///
/// Expected behavior:
/// - each row's act is refused with the table's code, or given;
/// - R has what the table says left, and is overrun where it says, an overrun never cleared;
/// - an overrun is recorded where the table says, once for each budget;
/// - each task the act opens carries what the table says.
#[test]
fn each_row_of_the_table_of_examples_comes_to_what_the_table_says() {
    let rows = drawn().into_iter().chain(moved());

    for (row, act, expected) in rows {
        assert_eq!(act(), expected, "{row}");
    }
}
