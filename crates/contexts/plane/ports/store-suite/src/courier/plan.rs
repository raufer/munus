// SPDX-License-Identifier: Apache-2.0
//! What the courier's clauses write and ask, as plans: stages of facts moved and signals kept,
//! each followed by what is due by a time; and the calls that carry a plan out on a store.
//!
//! A plan is data, so that the suite's own tests hold what each plan asks against what a right
//! store would answer from what the plan wrote, with no store.

use std::collections::BTreeMap;

use kernel::shape::ledger::{Bookmark, Signal, Time};
use store::{Beside, Courier, Due, Era, Error, Kept, Keys, Ledger};

use crate::calls::commit;
use crate::factory::answered;
use crate::fixture::{EMPTY, author, entry, fact, id, next, space, step};
use crate::judge;

/// Names one thing that falls due, or no longer does: its space, its id, and its due time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Timed {
    /// The space.
    pub(crate) space: &'static str,
    /// The fact's id, or what the signal names.
    pub(crate) id: &'static str,
    /// When it next falls due, or none.
    pub(crate) due: Option<u64>,
}

/// Holds one question of what is due: by a time, at most a limit, and what is due then, the
/// earliest first, as space, id and time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ask {
    /// The time asked.
    pub(crate) by: u64,
    /// The most items asked.
    pub(crate) limit: usize,
    /// What a right store answers.
    pub(crate) due: Vec<(&'static str, &'static str, u64)>,
}

/// Holds one stage of a plan: the facts a step moves in each space they name, or that a refused
/// step would move; the signals kept; and the questions asked after them.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct Stage {
    /// What happens in the stage, in words: a broken clause names the stage by it.
    pub(crate) what: &'static str,
    /// The facts moved, each in its space.
    pub(crate) facts: Vec<Timed>,
    /// Whether the steps that would move them are refused, so that they move nothing.
    pub(crate) refused: bool,
    /// The heartbeats kept, each with the due time of its value.
    pub(crate) signals: Vec<Timed>,
    /// The progress kept, each with the due time of its value: another kind of signal, which
    /// may name a thing a heartbeat names.
    pub(crate) progress: Vec<Timed>,
    /// What is asked after the stage.
    pub(crate) asks: Vec<Ask>,
}

/// Returns a thing that falls due at a time.
const fn at(space: &'static str, id: &'static str, due: u64) -> Timed {
    Timed {
        space,
        id,
        due: Some(due),
    }
}

/// Returns a thing that no longer falls due.
const fn never(space: &'static str, id: &'static str) -> Timed {
    Timed {
        space,
        id,
        due: None,
    }
}

/// Returns a question of what is due.
fn ask(by: u64, limit: usize, due: &[(&'static str, &'static str, u64)]) -> Ask {
    Ask {
        by,
        limit,
        due: due.to_vec(),
    }
}

/// Returns the plan that asks by the time given and never by the store's clock: facts due at 1,
/// 2 and 3, one due `far` ahead of the store's time, and one never due.
pub(crate) fn asked(far: u64) -> Vec<Stage> {
    vec![Stage {
        what: "facts due at 1, 2 and 3, one far ahead and one never were written",
        facts: vec![
            at("a", "d1", 1),
            at("a", "d2", 2),
            at("a", "d3", 3),
            at("a", "far", far),
            never("a", "never"),
        ],
        asks: vec![
            ask(2, 100, &[("a", "d1", 1), ("a", "d2", 2)]),
            ask(
                far,
                100,
                &[
                    ("a", "d1", 1),
                    ("a", "d2", 2),
                    ("a", "d3", 3),
                    ("a", "far", far),
                ],
            ),
            ask(0, 100, &[]),
        ],
        ..Stage::default()
    }]
}

/// Returns the plan of what is due across two spaces: interleaved times, two due at one time,
/// and limits that never cut between those two.
pub(crate) fn spread() -> Vec<Stage> {
    let all = [
        ("a", "a1", 10),
        ("b", "b1", 20),
        ("a", "a2", 30),
        ("b", "b2", 40),
        ("a", "a3", 50),
        ("b", "b3", 60),
        ("a", "a4", 60),
    ];
    vec![Stage {
        what: "seven facts due at interleaved times were written in two spaces",
        facts: all.iter().map(|(s, i, t)| at(s, i, *t)).collect(),
        asks: vec![
            ask(1000, 100, &all),
            ask(1000, 7, &all),
            ask(1000, 5, &all[..5]),
            ask(1000, 3, &all[..3]),
            ask(1000, 1, &all[..1]),
            ask(45, 100, &all[..4]),
        ],
        ..Stage::default()
    }]
}

/// Returns the plan of what is due as steps move it: one moved later, one cleared, one that a
/// refused step would make due, and each asked again after the steps.
pub(crate) fn moved() -> Vec<Stage> {
    vec![
        Stage {
            what: "`d1` and `d2` were made due at 10 and 20",
            facts: vec![at("a", "d1", 10), at("a", "d2", 20)],
            asks: vec![ask(100, 100, &[("a", "d1", 10), ("a", "d2", 20)])],
            ..Stage::default()
        },
        Stage {
            what: "a step moved `d1` to 40",
            facts: vec![at("a", "d1", 40)],
            asks: vec![
                ask(100, 100, &[("a", "d2", 20), ("a", "d1", 40)]),
                ask(30, 100, &[("a", "d2", 20)]),
            ],
            ..Stage::default()
        },
        Stage {
            what: "a step cleared the due time of `d2`",
            facts: vec![never("a", "d2")],
            asks: vec![ask(100, 100, &[("a", "d1", 40)])],
            ..Stage::default()
        },
        Stage {
            what: "a refused step would have made `d3` due and cleared `d1`",
            facts: vec![at("a", "d3", 5), never("a", "d1")],
            refused: true,
            asks: vec![ask(100, 100, &[("a", "d1", 40)])],
            ..Stage::default()
        },
        Stage {
            what: "a step in `b` made `e1` due at 1",
            facts: vec![at("b", "e1", 1)],
            asks: vec![ask(100, 100, &[("b", "e1", 1), ("a", "d1", 40)])],
            ..Stage::default()
        },
    ]
}

/// Returns the plan of a heartbeat's next due time about things that carry no due fact: kept at
/// 5, then at 50, then at 30, then with none; and another's in another space.
pub(crate) fn signalled() -> Vec<Stage> {
    let kept = |what, signals: Vec<Timed>, asks: Vec<Ask>| Stage {
        what,
        signals,
        asks,
        ..Stage::default()
    };
    vec![
        kept(
            "heartbeats about `t1` due at 5 and about `t2` in `b` due at 7 were kept",
            vec![at("a", "t1", 5), at("b", "t2", 7)],
            vec![ask(100, 100, &[("a", "t1", 5), ("b", "t2", 7)])],
        ),
        Stage {
            what: "a heartbeat about `t3` due at 11 and its progress due at 9 were kept",
            signals: vec![at("a", "t3", 11)],
            progress: vec![at("a", "t3", 9)],
            asks: vec![ask(
                100,
                100,
                &[
                    ("a", "t1", 5),
                    ("b", "t2", 7),
                    ("a", "t3", 9),
                    ("a", "t3", 11),
                ],
            )],
            ..Stage::default()
        },
        kept(
            "the heartbeat about `t3` was kept with no due time, and its progress at 9 stays",
            vec![never("a", "t3")],
            vec![ask(
                100,
                100,
                &[("a", "t1", 5), ("b", "t2", 7), ("a", "t3", 9)],
            )],
        ),
        Stage {
            what: "the progress about `t3` was kept with no due time",
            progress: vec![never("a", "t3")],
            asks: vec![ask(100, 100, &[("a", "t1", 5), ("b", "t2", 7)])],
            ..Stage::default()
        },
        kept(
            "a heartbeat about `t1` due at 50 was kept",
            vec![at("a", "t1", 50)],
            vec![
                ask(100, 100, &[("b", "t2", 7), ("a", "t1", 50)]),
                ask(10, 100, &[("b", "t2", 7)]),
            ],
        ),
        kept(
            "a heartbeat about `t1` due at 30 was kept",
            vec![at("a", "t1", 30)],
            vec![ask(100, 100, &[("b", "t2", 7), ("a", "t1", 30)])],
        ),
        kept(
            "a heartbeat about `t1` was kept with no due time",
            vec![never("a", "t1")],
            vec![ask(100, 100, &[("b", "t2", 7)])],
        ),
    ]
}

/// Returns what a right store answers to a question: what is due by its time, the earliest
/// first, at most its limit.
pub(crate) fn answer(ask: &Ask) -> Vec<Due> {
    ask.due
        .iter()
        .map(|(s, about, at)| Due {
            space: space(s),
            about: id(about),
            at: Time(*at),
        })
        .collect()
}

/// Carries a plan out on a store: each stage's facts moved by one step in each space they name,
/// or refused, its signals kept, and each question asked twice, since nothing reserves an item.
pub(crate) async fn carried<S: Ledger + Beside + Courier>(
    store: &S,
    era: Era,
    time: Time,
    plan: &[Stage],
) -> Result<(), String> {
    let mut heads: BTreeMap<&str, Bookmark> = BTreeMap::new();
    for (n, stage) in (0_u64..).zip(plan) {
        let mut spaces: Vec<&str> = stage.facts.iter().map(|timed| timed.space).collect();
        spaces.sort_unstable();
        spaces.dedup();
        for name in spaces {
            let on = heads.get(name).copied().unwrap_or(EMPTY);
            moved_in(store, era, time, stage, name, on, n).await?;
            if !stage.refused {
                heads.insert(name, next(on));
            }
        }
        let kinds = [
            (Signal::Heartbeat, &stage.signals),
            (Signal::Progress, &stage.progress),
        ];
        for (signal, kept) in kinds {
            for timed in kept {
                let value = Kept {
                    at: Time(time.0.saturating_add(n)),
                    value: b"beat".to_vec(),
                    due: timed.due.map(Time),
                };
                let (s, about) = (space(timed.space), id(timed.id));
                answered("keep", store.keep(&s, signal, &about, value).await)?;
            }
        }
        for question in &stage.asks {
            for asking in ["", ", asked again"] {
                let what = format!(
                    "what is due by {}, at most {}, once {}{asking}",
                    question.by, question.limit, stage.what
                );
                let found = store.due(Time(question.by), question.limit).await;
                judge::due(&what, &answered("due", found)?, &answer(question))?;
            }
        }
    }
    Ok(())
}

/// Commits the step of one stage in one space, of one entry and the stage's facts there; or, for
/// a refused stage, the step whose entry repeats the space's first entry's id, which is refused.
async fn moved_in<L: Ledger>(
    store: &L,
    era: Era,
    time: Time,
    stage: &Stage,
    name: &'static str,
    on: Bookmark,
    n: u64,
) -> Result<(), String> {
    let s = space(name);
    let facts = stage
        .facts
        .iter()
        .filter(|timed| timed.space == name)
        .map(|timed| {
            let keys = Keys {
                due: timed.due.map(Time),
                ..Keys::default()
            };
            fact(timed.id, timed.id.as_bytes(), keys)
        })
        .collect();
    let first = format!("{name}0");
    let made = if stage.refused {
        first
    } else {
        format!("{name}{n}")
    };
    let made = vec![entry(next(on), time.0, &author("p"), &made, b"due")];
    let answer = commit(store, step(&s, era, on, made, facts)).await;
    if stage.refused {
        judge::refused(&answer, Error::IdRecorded)
    } else {
        judge::landed(&answer, next(on))
    }
}

#[cfg(test)]
mod tests;
