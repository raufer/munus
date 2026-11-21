// SPDX-License-Identifier: Apache-2.0
//! Budgets moved up the tree of tasks (§1.5), on a walk drawn from a seed: the law of the tree,
//! P19 and what a draw may give.

use munus_kernel::ledger::budget::{self, Refused};
use munus_kernel::shape::ledger::Carried;

use crate::ledger::budgets::{Budgets, meter};
use crate::ledger::properties::{kept_is_the_tree, p19};
use crate::ledger::seeded::Seeded;

/// How many walks, and how many moves each makes.
const WALKS: u64 = 300;
const MOVES: usize = 60;

/// The meters a walk states budgets on.
const METERS: [&str; 2] = ["money", "tokens"];

/// A gated send that waits: its carrier, what it states on each meter, and its copies.
type Held = (String, Vec<(&'static str, i64)>, i64);

/// One walk's space, with the carriers it made, open and ended.
#[derive(Default)]
struct Walk {
    space: Budgets,
    open: Vec<String>,
    ended: Vec<String>,
    waiting: Vec<Held>,
    made: usize,
}

impl Walk {
    /// Returns a carrier's name not used before.
    fn fresh(&mut self, word: &str) -> String {
        self.made += 1;
        format!("{word}{}", self.made)
    }

    /// Returns what a send states: on each meter, at one draw in two, an amount below 9.
    fn stated(seeded: &mut Seeded) -> Vec<(&'static str, i64)> {
        let mut stated = Vec::new();
        for named in METERS {
            if seeded.one_in(2) {
                stated.push((named, seeded.amount(9)));
            }
        }
        stated
    }

    /// Makes one move drawn from `seeded`; returns what was left, on each meter stated, of the
    /// budget a send drew on before it drew, with the sum it drew and how it came out.
    fn step(&mut self, seeded: &mut Seeded) -> Vec<(Option<Carried>, i64, Result<(), Refused>)> {
        let under = if seeded.one_in(5) {
            None
        } else {
            seeded.pick(&self.open).cloned()
        };
        match seeded.below(6) {
            0 | 1 => {
                let copies = 1 + seeded.below(3);
                let opens: Vec<String> = (0..copies).map(|_| self.fresh("t")).collect();
                let stated = Self::stated(seeded);
                let before = self.before(under.as_deref(), &stated, i64::try_from(copies).unwrap());
                let names: Vec<&str> = opens.iter().map(String::as_str).collect();
                let came = self.space.open(&names, under.as_deref(), &stated);
                if came.is_ok() {
                    self.open.extend(opens);
                }
                before
                    .into_iter()
                    .map(|(kept, sum)| (kept, sum, came))
                    .collect()
            }
            2 => {
                let gated = self.fresh("g");
                let stated = Self::stated(seeded);
                let copies = 1 + seeded.amount(3);
                let before = self.before(under.as_deref(), &stated, copies);
                let came = self.space.hold(&gated, under.as_deref(), &stated, copies);
                if came.is_ok() {
                    self.waiting.push((gated, stated, copies));
                }
                before
                    .into_iter()
                    .map(|(kept, sum)| (kept, sum, came))
                    .collect()
            }
            3 => {
                if let Some(at) =
                    usize::try_from(seeded.below(u64::try_from(self.waiting.len()).unwrap()))
                        .ok()
                        .filter(|_| !self.waiting.is_empty())
                {
                    let (gated, stated, copies) = self.waiting.remove(at);
                    if seeded.one_in(2) {
                        let tasks: Vec<String> = (0..copies).map(|_| self.fresh("t")).collect();
                        let names: Vec<&str> = tasks.iter().map(String::as_str).collect();
                        for (named, each) in &stated {
                            self.space.pass(&gated, &names, named, *each);
                        }
                        self.open.extend(tasks);
                    } else {
                        self.space.end(&gated);
                    }
                }
                Vec::new()
            }
            4 => {
                let all: Vec<String> = self.open.iter().chain(&self.ended).cloned().collect();
                if let (Some(task), Some(named)) =
                    (seeded.pick(&all).cloned(), seeded.pick(&METERS).copied())
                {
                    let amount = seeded.amount(7);
                    self.space.cost(&task, named, amount);
                }
                Vec::new()
            }
            _ => {
                if let Some(task) = seeded.pick(&self.open).cloned() {
                    self.space.end(&task);
                    self.open.retain(|open| *open != task);
                    self.ended.push(task);
                }
                Vec::new()
            }
        }
    }

    /// Returns, for each meter `stated` names, the budget a send under `under` would draw on, as
    /// it stands, and the sum it would draw for `copies`.
    fn before(
        &self,
        under: Option<&str>,
        stated: &[(&str, i64)],
        copies: i64,
    ) -> Vec<(Option<Carried>, i64)> {
        stated
            .iter()
            .map(|(named, each)| {
                let meter = meter(named);
                let above = under.and_then(|task| self.space.home(task, &meter));
                let kept = above.and_then(|at| self.space.state.budgets.get(&(at, meter)).cloned());
                (kept, each * copies)
            })
            .collect()
    }
}

/// On a walk of draws, held draws, passes, releases, costs and endings, the numbers kept for
/// each budget are those computed from scratch, and every budget passed carries an overrun.
///
/// Scenario: 300 walks of 60 moves each, drawn from the seeds 0 to 299, on the meters `money`
/// and `tokens`: sends of one to three tasks under an open task or none, each stating an amount
/// below 9 on a meter at one draw in two; gated sends holding their draw; the pass of a held
/// draw into its tasks, or its release; costs below 7 against any task, open or ended; and the
/// end of an open task (§1.5, P19).
///
/// Expected behavior:
/// - after every move, each budget's allotted and used are those `ledger::budget::tree`
///   computes from the tree and the costs;
/// - after every move, every budget passed carries an overrun, and none recorded is cleared.
#[test]
fn on_a_walk_the_numbers_kept_are_the_tree_s_and_every_budget_passed_is_overrun() {
    for seed in 0..WALKS {
        let mut seeded = Seeded::new(seed);
        let mut walk = Walk::default();
        for step in 0..MOVES {
            let overrun: Vec<_> = walk
                .space
                .state
                .budgets
                .iter()
                .filter(|(_, carried)| carried.overrun)
                .map(|(key, _)| key.clone())
                .collect();
            walk.step(&mut seeded);
            let state = &walk.space.state;
            kept_is_the_tree(state, &walk.space.costs)
                .unwrap_or_else(|broke| panic!("seed {seed}, move {step}: {broke}"));
            p19(state, &walk.space.costs)
                .unwrap_or_else(|broke| panic!("seed {seed}, move {step}: {broke}"));
            for key in overrun {
                assert!(
                    state
                        .budgets
                        .get(&key)
                        .is_some_and(|carried| carried.overrun),
                    "seed {seed}, move {step}: an overrun at {key:?} was cleared"
                );
            }
        }
    }
}

/// On a walk, no send is given more than the nearest budget above it had left in the step that
/// gave it, and one is refused only where it would have been.
///
/// Scenario: the walks above, from the same seeds; at each send and each gated send, on each
/// meter it states, the budget it draws on as it stood before the step (§1.5, P19).
///
/// Expected behavior:
/// - a send is given where, and only where, on every meter it states, nothing above bounds it,
///   or the sum is no more than was left there and no overrun was recorded there;
/// - a send is refused `overrun` only at a budget with an overrun, and `over_budget` only where
///   the sum is more than was left, with what was left.
#[test]
fn on_a_walk_no_send_is_given_more_than_the_nearest_budget_above_had_left() {
    for seed in 0..WALKS {
        let mut seeded = Seeded::new(seed);
        let mut walk = Walk::default();
        for step in 0..MOVES {
            let drawn = walk.step(&mut seeded);
            let fits = drawn.iter().all(|(kept, sum, _)| {
                kept.as_ref()
                    .is_none_or(|kept| !kept.overrun && *sum <= budget::left(kept).0)
            });
            if !fits {
                assert!(
                    drawn.iter().all(|(_, _, came)| came.is_err()),
                    "seed {seed}, move {step}: given past what was left"
                );
            }
            for (kept, sum, came) in &drawn {
                match came {
                    Ok(()) => assert!(fits, "seed {seed}, move {step}: given past what was left"),
                    Err(Refused::Overrun) => assert!(
                        drawn
                            .iter()
                            .any(|(kept, _, _)| kept.as_ref().is_some_and(|kept| kept.overrun)),
                        "seed {seed}, move {step}"
                    ),
                    Err(Refused::OverBudget { left }) => assert!(
                        drawn.iter().any(|(kept, sum, _)| kept
                            .as_ref()
                            .is_some_and(|kept| budget::left(kept) == *left && *sum > left.0)),
                        "seed {seed}, move {step}: {kept:?} {sum}"
                    ),
                }
            }
        }
    }
}

/// A cost that passes two budgets records an overrun at each, the earliest given first.
///
/// Scenario: R carrying 10 on `money`, C given 5 under it and ended with nothing used; a late
/// cost of 11 against C, which passes C's budget and, through C's end, R's (§1.5).
///
/// Expected behavior:
/// - the cost records an overrun at R, then at C;
/// - both R and C carry an overrun.
#[test]
fn a_cost_that_passes_two_budgets_records_an_overrun_at_each_the_earliest_given_first() {
    let mut space = Budgets::default();
    space.open(&["R"], None, &[("money", 10)]).unwrap();
    space.open(&["C"], Some("R"), &[("money", 5)]).unwrap();
    space.end("C");

    let overruns = space.cost("C", "money", 11);

    assert_eq!(
        overruns
            .iter()
            .map(|carrier| carrier.0.as_str())
            .collect::<Vec<_>>(),
        ["R", "C"]
    );
    assert!(["R", "C"].iter().all(|carrier| {
        space
            .kept(carrier, &meter("money"))
            .is_some_and(|carried| carried.overrun)
    }));
}
