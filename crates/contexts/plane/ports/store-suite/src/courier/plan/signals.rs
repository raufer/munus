// SPDX-License-Identifier: Apache-2.0
//! The courier's plans of signals: each a fact's one due time, which a signal moves only where it
//! stands and the fact has not moved since the signal was decided.

use super::{Beat, Stage, Timed, ask, beat, due_at, never, progress};

/// An item of what is due in a plan of signals, as space, id and time.
type Item = (&'static str, &'static str, u64);

/// Returns a stage of facts moved and signals kept, followed by one question by 1000 with no
/// limit that cuts.
fn staged(what: &'static str, facts: Vec<Timed>, signals: Vec<Beat>, due: &[Item]) -> Stage {
    Stage {
        what,
        facts,
        signals,
        asks: vec![ask(1000, 100, due)],
        ..Stage::default()
    }
}

/// Returns what is due in the plan of moves, with `f1` and `f2` of `a` at the times given, in the
/// list's order of due time, space and id.
fn standing(f1: u64, f2: u64) -> Vec<Item> {
    let mut due = vec![
        ("a", "f1", f1),
        ("a", "f2", f2),
        ("b", "e1", 70),
        ("b", "f1", 80),
    ];
    due.sort_by_key(|(space, id, at)| (*at, *space, *id));
    due
}

/// Returns the plan of signals that move a fact's due time where the fact has not moved since
/// they were decided, and of those that move nothing because it has; `f1` is a fact of `a` and of
/// `b`, and each step in `a` lands at the next revision.
pub(crate) fn moves() -> Vec<Stage> {
    let mut first = staged(
        "a heartbeat about `f1` decided at its last move, (1, 1), stated 150",
        Vec::new(),
        vec![beat("f1", Some(150), (1, 1))],
        &standing(150, 200),
    );
    first
        .asks
        .push(ask(120, 100, &[("b", "e1", 70), ("b", "f1", 80)]));
    let made = vec![
        due_at("a", "f1", 100),
        due_at("a", "f2", 200),
        never("a", "f3"),
        due_at("b", "e1", 70),
        due_at("b", "f1", 80),
    ];
    let mut stages = vec![
        staged(
            "`f1` and `f2` of `a` were made due at 100 and 200, `f3` with none, at (1, 1); `f1` \
             and `e1` of `b` at 80 and 70",
            made,
            Vec::new(),
            &standing(100, 200),
        ),
        first,
        staged(
            "a step moved `f3` at (1, 2), and a heartbeat about `f1` decided there stated 50",
            vec![never("a", "f3")],
            vec![beat("f1", Some(50), (1, 2))],
            &standing(50, 200),
        ),
        staged(
            "a step moved `f2` to 300 at (1, 3); heartbeats decided at (1, 2) stated 10 for `f2`, \
             which moved since, and 45 for `f1`, which did not",
            vec![due_at("a", "f2", 300)],
            vec![beat("f2", Some(10), (1, 2)), beat("f1", Some(45), (1, 2))],
            &standing(45, 300),
        ),
        staged(
            "a step stated 45 again for `f1` at (1, 4), and a heartbeat decided at (1, 3) \
             stated 400",
            vec![due_at("a", "f1", 45)],
            vec![beat("f1", Some(400), (1, 3))],
            &standing(45, 300),
        ),
    ];
    stages.extend(moves_on());
    stages
}

/// Returns the last stages of the plan of moves: a refused step, a later generation, and a
/// signal about a fact of another space.
fn moves_on() -> [Stage; 3] {
    let mut refused = staged(
        "a refused step would have moved `f2` to 5 and cleared `f1`; a heartbeat about `f2` \
         decided at (1, 4) stated 250",
        vec![due_at("a", "f2", 5), never("a", "f1")],
        vec![beat("f2", Some(250), (1, 4))],
        &standing(45, 250),
    );
    refused.refused = true;
    let mut later = staged(
        "a step began generation 2 at (2, 5), moving `f2` to 600; a progress decided there \
         stated 550, then a heartbeat decided at (1, 9) stated 20",
        vec![due_at("a", "f2", 600)],
        vec![
            progress("f2", Some(550), (2, 5)),
            beat("f2", Some(20), (1, 9)),
        ],
        &standing(45, 550),
    );
    later.later = true;
    let elsewhere = staged(
        "a heartbeat in `a` about `e1`, a fact of `b` alone, stated 5",
        Vec::new(),
        vec![beat("e1", Some(5), (2, 5))],
        &standing(45, 550),
    );
    [refused, later, elsewhere]
}

/// Returns the plan of signals that make and remove no due time: one stating none, ones about a
/// fact with no due time and about no fact, and late ones about a fact a step cleared.
pub(crate) fn kept_alone() -> Vec<Stage> {
    let both = [("b", "g3", 40), ("a", "g1", 100)];
    vec![
        staged(
            "`g1` of `a` was made due at 100 and `g2` with none, at (1, 1); `g3` of `b` at 40",
            vec![
                due_at("a", "g1", 100),
                never("a", "g2"),
                due_at("b", "g3", 40),
            ],
            Vec::new(),
            &both,
        ),
        staged(
            "a heartbeat about `g1` stated none; a heartbeat and a progress about `g2`, and a \
             heartbeat about `ghost`, which no fact is, stated 5 and 7",
            Vec::new(),
            vec![
                beat("g1", None, (1, 1)),
                beat("g2", Some(5), (1, 1)),
                progress("g2", Some(7), (1, 1)),
                beat("ghost", Some(5), (1, 1)),
            ],
            &both,
        ),
        staged(
            "a step cleared `g1` at (1, 2); heartbeats about it decided there and at (1, 1) \
             stated 10 and 15",
            vec![never("a", "g1")],
            vec![beat("g1", Some(10), (1, 2)), beat("g1", Some(15), (1, 1))],
            &[("b", "g3", 40)],
        ),
        staged(
            "a step made `g2` due at 300 at (1, 3), after values about it were kept",
            vec![due_at("a", "g2", 300)],
            Vec::new(),
            &[("b", "g3", 40), ("a", "g2", 300)],
        ),
    ]
}

/// Returns the plan of kinds of signal about one fact: a heartbeat and a progress move its one
/// due time, the last kept standing, and one that states none leaves it.
pub(crate) fn kinds() -> Vec<Stage> {
    let both = |k1, what, signals| {
        let mut stage = staged(
            what,
            Vec::new(),
            signals,
            &[("a", "k1", k1), ("a", "k2", 200)],
        );
        stage.asks.push(ask(1000, 1, &[("a", "k1", k1)]));
        stage
    };
    vec![
        staged(
            "`k1` and `k2` of `a` were made due at 100 and 200, at (1, 1)",
            vec![due_at("a", "k1", 100), due_at("a", "k2", 200)],
            Vec::new(),
            &[("a", "k1", 100), ("a", "k2", 200)],
        ),
        both(
            90,
            "a heartbeat about `k1` stated 120, then a progress about it 90",
            vec![
                beat("k1", Some(120), (1, 1)),
                progress("k1", Some(90), (1, 1)),
            ],
        ),
        both(
            90,
            "the heartbeat about `k1` was kept stating none",
            vec![beat("k1", None, (1, 1))],
        ),
        both(
            30,
            "the heartbeat about `k1` stated 30",
            vec![beat("k1", Some(30), (1, 1))],
        ),
    ]
}
