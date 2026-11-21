// SPDX-License-Identifier: Apache-2.0
//! What applies a verdict (§1, §9, clause 10): it appends the entries, puts each fact at its
//! new value, declares each role and serves each head, and a refusal leaves only what fell
//! due on its way.

use std::collections::BTreeMap;

use munus_kernel::ledger::{State, apply};
use munus_kernel::saying::send::{self, Send, Sent};
use munus_kernel::shape::ask::Verdict;
use munus_kernel::shape::envelope::Declared;
use munus_kernel::shape::ledger::{
    Digest, Entry, Fact, Generation, Id, Name, Outcome, Revision, Time,
};
use munus_kernel::shape::machine::{Refusal, Values};
use munus_kernel::shape::parties::{Author, Plane};
use munus_kernel::shape::seats::Hold;
use munus_kernel::shape::turn::{Item, Served};

use crate::talk::{agent, name, principal, registration, seat};

/// An entry at `revision`, by the plane, of no act's own.
fn entry(revision: u64) -> Entry {
    Entry {
        generation: Generation(1),
        revision: Revision(revision),
        time: Time(0),
        author: Author::Plane(Plane),
        act: munus_kernel::shape::act::Act::Take,
        declared: Declared::default(),
        id: Id(format!("e{revision}")),
        digest: Digest(String::new()),
        outcome: Outcome::Admitted,
        effects: Vec::new(),
    }
}

/// A verdict whose act is `act`, with `due` before it, carrying `facts` and serving `heads`.
fn verdict(
    due: Vec<Entry>,
    act: Result<Entry, Refusal>,
    facts: Vec<Fact>,
    heads: Vec<Served>,
) -> Verdict {
    Verdict {
        due,
        act,
        facts,
        measures: Vec::new(),
        budgets: Vec::new(),
        heads,
        receipt: None,
        signals: Vec::new(),
    }
}

/// Folding verdicts appends their entries, puts each fact at its last value, declares each
/// role and serves each head, in order.
///
/// Scenario: two verdicts folded from a space's start: the first, admitted at revision 1,
/// declares `agent`, puts ana's registration at its revision 1 and serves `t1` to bo's head;
/// the second, admitted at revision 2, puts the same registration again at its revision 2
/// and serves `t2` to bo's head.
///
/// Expected behavior:
/// - the ledger holds both entries, in order;
/// - `agent` is declared, and ana's registration stands at its last value, revision 2;
/// - bo's head holds `t1` then `t2`.
#[test]
fn folding_verdicts_appends_entries_puts_each_fact_at_its_last_value_and_serves_heads() {
    let ana = seat("agent", "ana");
    let bo = seat("agent", "bo");
    let served = |fact: &str| Served {
        seat: bo.clone(),
        word: Item::Task,
        fact: Id(fact.to_owned()),
    };
    let first = verdict(
        Vec::new(),
        Ok(entry(1)),
        vec![
            Fact::Role(agent()),
            Fact::Hold(Hold::Live(registration("ana", &ana, 1))),
        ],
        vec![served("t1")],
    );
    let second = verdict(
        Vec::new(),
        Ok(entry(2)),
        vec![Fact::Hold(Hold::Live(registration("ana", &ana, 2)))],
        vec![served("t2")],
    );

    let state = [first, second].iter().fold(State::default(), apply);

    assert_eq!(state.entries, [entry(1), entry(2)]);
    assert_eq!(state.roles.get(&name("agent")), Some(&agent()));
    assert_eq!(
        state.facts.get(&Id("ana's hold".to_owned())),
        Some(&Fact::Hold(Hold::Live(registration("ana", &ana, 2))))
    );
    assert_eq!(
        state.heads.get(&bo),
        Some(&vec![served("t1"), served("t2")])
    );
}

/// A refused verdict leaves the state but for what fell due on its way.
///
/// Scenario: a verdict refused `repeat`, folded into a space's start, that carries what fell
/// due on its way and nothing of its own, as each decider holds a refused act's verdict to: one
/// entry of the plane at revision 1, the registration that entry moved, and what it serves to
/// bo's head (§1.1).
///
/// Expected behavior:
/// - the ledger holds the entry that fell due, and no entry of the refused act;
/// - the registration the entry moved is held, at the value the verdict carries;
/// - bo's head holds what the entry served, and no role is declared.
#[test]
fn a_refused_verdict_leaves_the_state_but_for_what_fell_due_on_its_way() {
    let ana = seat("agent", "ana");
    let served = Served {
        seat: seat("agent", "bo"),
        word: Item::Ending,
        fact: Id("t1".to_owned()),
    };
    let refused = verdict(
        vec![entry(1)],
        Err(Refusal {
            code: Name("repeat".to_owned()),
            rule: None,
            values: Values::None,
        }),
        vec![Fact::Hold(Hold::Live(registration("ana", &ana, 1)))],
        vec![served.clone()],
    );

    let state = apply(State::default(), &refused);

    assert_eq!(state.entries, [entry(1)]);
    assert_eq!(
        state.facts,
        BTreeMap::from([(
            Id("ana's hold".to_owned()),
            Fact::Hold(Hold::Live(registration("ana", &ana, 1)))
        )])
    );
    assert_eq!(state.heads.get(&seat("agent", "bo")), Some(&vec![served]));
    assert!(state.roles.is_empty());
}

/// What ana's send of `x` to bo opens: its message and its task.
fn opened() -> send::Opened {
    send::opened(
        &Send {
            to: seat("agent", "bo"),
            content: Digest("x".to_owned()),
            deadline: None,
            budget: Vec::new(),
        },
        Sent {
            act: Id("s1".to_owned()),
            author: Author::Principal {
                principal: principal("ana"),
                seat: seat("agent", "ana"),
                capacity: None,
                chain: Vec::new(),
            },
            sender: seat("agent", "ana"),
            message: Id("message-1".to_owned()),
            task: Id("task-1".to_owned()),
            budgets: Vec::new(),
        },
        Time(0),
    )
}

/// Each kind of fact a verdict carries is kept under its own key, and nothing under another.
///
/// Scenario: a table of verdicts, each admitted at revision 1 and carrying one fact, folded
/// into a space's start: the role `agent`, ana's registration `ana's hold`, the message
/// `message-1` and the task `task-1` that ana's send to bo opens. What varies is the fact.
///
/// Expected behavior:
/// - the role is declared under its name, `agent`, and no fact is held;
/// - each other fact is held under its own id, whole, and no other fact is held and no role
///   declared.
#[test]
fn each_kind_of_fact_is_kept_under_its_own_key_and_nothing_under_another() {
    let opened = opened();
    let cases = [
        (Fact::Role(agent()), None),
        (
            Fact::Hold(Hold::Live(registration("ana", &seat("agent", "ana"), 1))),
            Some("ana's hold"),
        ),
        (Fact::Message(opened.message), Some("message-1")),
        (Fact::Task(opened.task), Some("task-1")),
    ];

    for (fact, id) in cases {
        let state = apply(
            State::default(),
            &verdict(Vec::new(), Ok(entry(1)), vec![fact.clone()], Vec::new()),
        );
        match id {
            None => {
                assert_eq!(state.roles, BTreeMap::from([(name("agent"), agent())]));
                assert!(state.facts.is_empty());
            }
            Some(id) => {
                assert_eq!(
                    state.facts,
                    BTreeMap::from([(Id(id.to_owned()), fact)]),
                    "{id}"
                );
                assert!(state.roles.is_empty(), "{id}");
            }
        }
    }
}

/// The budget of 10 on `money` that `task-1` carries, with `used` used under it.
fn carried(used: i64) -> munus_kernel::shape::ledger::Carried {
    munus_kernel::shape::ledger::Carried {
        carrier: Id("task-1".to_owned()),
        budget: munus_kernel::shape::ledger::Budget {
            meter: munus_kernel::shape::ledger::Meter(name("money")),
            amount: munus_kernel::shape::ledger::Amount(10),
            drawn_on: None,
        },
        open: true,
        allotted: munus_kernel::shape::ledger::Amount(0),
        used: munus_kernel::shape::ledger::Amount(used),
        overrun: false,
    }
}

/// Folding verdicts puts each budget at its last numbers and appends what each adds to a measure
/// over a window at the time of its step.
///
/// Scenario: two verdicts folded from a space's start, admitted at revisions 1 and 2, at the
/// times 7 and 9: the first gives `task-1` 10 on `money` and adds 3 to bo's group of the measure
/// `spent`; the second puts the same budget with 4 used, and adds 2 to the same group (§1.4,
/// §1.5).
///
/// Expected behavior:
/// - the budget of `task-1` on `money` stands at the second verdict's numbers, 4 used;
/// - bo's group of `spent` holds 3 at time 7, then 2 at time 9, and no other group is held.
#[test]
fn folding_verdicts_puts_each_budget_at_its_last_numbers_and_appends_each_measure_at_its_step() {
    let measure = munus_kernel::shape::ledger::Measure {
        name: name("spent"),
    };
    let group = vec![munus_kernel::shape::ledger::Grouped::Party(
        munus_kernel::shape::parties::Party::Seat(seat("agent", "bo")),
    )];
    let at = |revision: u64, time: u64, used: i64, amount: i64| {
        let mut stepped = verdict(
            Vec::new(),
            Ok(Entry {
                time: Time(time),
                ..entry(revision)
            }),
            Vec::new(),
            Vec::new(),
        );
        stepped.budgets = vec![carried(used)];
        stepped.measures = vec![munus_kernel::shape::ledger::Appended {
            measure: measure.clone(),
            group: group.clone(),
            amount,
        }];
        stepped
    };

    let state = [at(1, 7, 0, 3), at(2, 9, 4, 2)]
        .iter()
        .fold(State::default(), apply);

    assert_eq!(
        state.budgets,
        BTreeMap::from([(
            (
                Id("task-1".to_owned()),
                munus_kernel::shape::ledger::Meter(name("money"))
            ),
            carried(4)
        )])
    );
    assert_eq!(
        state.measures,
        BTreeMap::from([((measure, group), vec![(Time(7), 3), (Time(9), 2)])])
    );
}

/// A measure is appended at the time of its verdict's last entry, and a verdict with no entry
/// appends nothing.
///
/// Scenario: a verdict whose entry of the plane, fallen due on its way at revision 1, stands at
/// time 3, before its act's entry at revision 2 at time 7, and that adds 3 to bo's group of the
/// measure `spent`; then a verdict refused with nothing fallen due on its way, which makes no
/// entry, carrying 5 for the same group, folded after it (§1.4, §8.1, step 6).
///
/// Expected behavior:
/// - the group holds 3 at time 7, the time of the act's entry, and not at 3;
/// - the refused verdict appends nothing to it.
#[test]
fn a_measure_is_appended_at_its_verdict_s_last_entry_and_a_verdict_with_none_appends_nothing() {
    let measure = munus_kernel::shape::ledger::Measure {
        name: name("spent"),
    };
    let group = vec![munus_kernel::shape::ledger::Grouped::Party(
        munus_kernel::shape::parties::Party::Seat(seat("agent", "bo")),
    )];
    let appended = |amount| {
        vec![munus_kernel::shape::ledger::Appended {
            measure: measure.clone(),
            group: group.clone(),
            amount,
        }]
    };
    let mut stepped = verdict(
        vec![Entry {
            time: Time(3),
            ..entry(1)
        }],
        Ok(Entry {
            time: Time(7),
            ..entry(2)
        }),
        Vec::new(),
        Vec::new(),
    );
    stepped.measures = appended(3);
    let mut refused = verdict(
        Vec::new(),
        Err(Refusal {
            code: Name("repeat".to_owned()),
            rule: None,
            values: Values::None,
        }),
        Vec::new(),
        Vec::new(),
    );
    refused.measures = appended(5);

    let state = [stepped, refused].iter().fold(State::default(), apply);

    assert_eq!(
        state.measures,
        BTreeMap::from([((measure, group), vec![(Time(7), 3)])])
    );
}
