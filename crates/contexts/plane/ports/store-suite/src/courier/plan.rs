// SPDX-License-Identifier: Apache-2.0
//! What the courier's clauses write and ask, as plans: stages of facts moved and signals kept,
//! each followed by what is due by a time; and the calls that carry a plan out on a store.
//!
//! A plan is data, so that the suite's own tests hold what each plan asks against what a right
//! store would answer from what the plan wrote, with no store. A fact has one due time: a step
//! makes, moves or removes it, and a signal kept with a due time moves one that stands where the
//! fact's last step is at or before the bookmark the signal was decided at.

use std::collections::BTreeMap;

use kernel::shape::ledger::{Bookmark, Signal, Time};
use store::{Beside, By, Courier, Due, Era, Error, Kept, Keys, Ledger};

use crate::calls::{commit, found};
use crate::factory::answered;
use crate::fixture::{EMPTY, at, author, entry, fact, id, next, space, step};
use crate::judge;

mod signals;

pub(crate) use signals::{kept_alone, kinds, moves};

/// Names one fact that falls due, or no longer does: its space, its id, and its due time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Timed {
    /// The space.
    pub(crate) space: &'static str,
    /// The fact's id.
    pub(crate) id: &'static str,
    /// When it next falls due, or none.
    pub(crate) due: Option<u64>,
}

/// Names one signal kept: its kind, its space, what it names, the due time of its value, and the
/// bookmark its decider read at, as a generation and a revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Beat {
    /// The kind of signal.
    pub(crate) kind: Signal,
    /// The space.
    pub(crate) space: &'static str,
    /// What it names.
    pub(crate) id: &'static str,
    /// The due time its value states, or none.
    pub(crate) due: Option<u64>,
    /// The bookmark its decider read at.
    pub(crate) decided: (u64, u64),
}

/// Holds one question of what is due: by a time, after an item or from the start, at most a
/// limit, and what is due then, the earliest first, as space, id and time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ask {
    /// The time asked.
    pub(crate) by: u64,
    /// The item it reads on after, as space, id and time, or none to read from the start.
    pub(crate) after: Option<(&'static str, &'static str, u64)>,
    /// The most items asked.
    pub(crate) limit: usize,
    /// What a right store answers.
    pub(crate) due: Vec<(&'static str, &'static str, u64)>,
}

/// Holds one stage of a plan: the facts a step moves in each space they name, or that a refused
/// step would move; the signals kept after the steps, in order; and the questions asked after
/// them.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct Stage {
    /// What happens in the stage, in words: a broken clause names the stage by it.
    pub(crate) what: &'static str,
    /// The facts moved, each in its space.
    pub(crate) facts: Vec<Timed>,
    /// Whether the steps that would move them are refused, so that they move nothing.
    pub(crate) refused: bool,
    /// Whether the steps begin a later generation of their space.
    pub(crate) later: bool,
    /// The signals kept, in the order they are kept.
    pub(crate) signals: Vec<Beat>,
    /// What is asked after the stage.
    pub(crate) asks: Vec<Ask>,
}

/// Returns a fact that falls due at a time.
const fn due_at(space: &'static str, id: &'static str, due: u64) -> Timed {
    Timed {
        space,
        id,
        due: Some(due),
    }
}

/// Returns a fact that does not fall due.
const fn never(space: &'static str, id: &'static str) -> Timed {
    Timed {
        space,
        id,
        due: None,
    }
}

/// Returns a heartbeat in `a`, stating a due time or none, decided at a bookmark.
const fn beat(id: &'static str, due: Option<u64>, decided: (u64, u64)) -> Beat {
    Beat {
        kind: Signal::Heartbeat,
        space: "a",
        id,
        due,
        decided,
    }
}

/// Returns a progress in `a`, stating a due time or none, decided at a bookmark.
const fn progress(id: &'static str, due: Option<u64>, decided: (u64, u64)) -> Beat {
    Beat {
        kind: Signal::Progress,
        ..beat(id, due, decided)
    }
}

/// Returns a question of what is due, from the start.
fn ask(by: u64, limit: usize, due: &[(&'static str, &'static str, u64)]) -> Ask {
    Ask {
        by,
        after: None,
        limit,
        due: due.to_vec(),
    }
}

/// Returns a question of what is due after an item, given as space, id and time.
fn on(
    by: u64,
    after: (&'static str, &'static str, u64),
    limit: usize,
    due: &[(&'static str, &'static str, u64)],
) -> Ask {
    Ask {
        after: Some(after),
        ..ask(by, limit, due)
    }
}

/// Returns the head after a stage's step on `on`: the next revision, in the next generation
/// where the stage begins one.
pub(crate) const fn after(on: Bookmark, stage: &Stage) -> Bookmark {
    if stage.later {
        at(on.generation.0 + 1, on.revision.0 + 1)
    } else {
        next(on)
    }
}

/// Returns the plan that asks by the time given and never by the store's clock: facts due at 1,
/// 2 and 3, one due `far` ahead of the store's time, and one never due.
pub(crate) fn asked(far: u64) -> Vec<Stage> {
    vec![Stage {
        what: "facts due at 1, 2 and 3, one far ahead and one never were written",
        facts: vec![
            due_at("a", "d1", 1),
            due_at("a", "d2", 2),
            due_at("a", "d3", 3),
            due_at("a", "far", far),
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

/// Returns the plan of what is due across two spaces: interleaved times, and two due at one time,
/// which come in the order of their spaces.
pub(crate) fn spread() -> Vec<Stage> {
    let all = [
        ("a", "a1", 10),
        ("b", "b1", 20),
        ("a", "a2", 30),
        ("b", "b2", 40),
        ("a", "a3", 50),
        ("a", "a4", 60),
        ("b", "b3", 60),
    ];
    vec![Stage {
        what: "seven facts due at interleaved times were written in two spaces",
        facts: all.iter().map(|(s, i, t)| due_at(s, i, *t)).collect(),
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

/// Returns the plan of the list's one order: eleven facts in four spaces, due at times two, three
/// or four share, where the order of id would differ from the order of space at 30; and at 40,
/// names of upper and lower case and beyond ASCII, whose order by their bytes differs from any
/// collation's: `B` before `a` before `é` among spaces, `f1` before `é1` among ids. Each is asked
/// from the start, at limits that cut a time's items, and after an item, in the list or not.
pub(crate) fn read_on() -> Vec<Stage> {
    let all = [
        ("a", "a1", 10),
        ("b", "b1", 10),
        ("a", "a2", 20),
        ("a", "a3", 20),
        ("b", "b2", 20),
        ("a", "z1", 30),
        ("b", "b3", 30),
        ("B", "m1", 40),
        ("a", "f1", 40),
        ("a", "é1", 40),
        ("é", "Z1", 40),
    ];
    vec![Stage {
        what: "eleven facts due at times two, three or four share were written in four spaces",
        facts: all.iter().map(|(s, i, t)| due_at(s, i, *t)).collect(),
        asks: vec![
            ask(1000, 100, &all),
            ask(1000, 6, &all[..6]),
            ask(1000, 8, &all[..8]),
            ask(1000, 10, &all[..10]),
            on(1000, ("a", "a0", 0), 100, &all),
            on(1000, ("a", "a1", 10), 100, &all[1..]),
            on(1000, ("a", "a2", 20), 2, &all[3..5]),
            on(1000, ("a", "zz", 20), 100, &all[4..]),
            on(1000, ("b", "b2", 20), 100, &all[5..]),
            on(25, ("a", "a3", 20), 100, &all[4..5]),
            on(35, ("b", "b3", 30), 100, &[]),
            on(1000, ("b", "b3", 30), 2, &all[7..9]),
            on(1000, ("B", "m1", 40), 100, &all[8..]),
            on(1000, ("a", "f1", 40), 1, &all[9..10]),
            on(1000, ("é", "Z1", 40), 100, &[]),
            on(1000, ("b", "a", 5), 1, &all[..1]),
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
            facts: vec![due_at("a", "d1", 10), due_at("a", "d2", 20)],
            asks: vec![ask(100, 100, &[("a", "d1", 10), ("a", "d2", 20)])],
            ..Stage::default()
        },
        Stage {
            what: "a step moved `d1` to 40",
            facts: vec![due_at("a", "d1", 40)],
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
            facts: vec![due_at("a", "d3", 5), never("a", "d1")],
            refused: true,
            asks: vec![ask(100, 100, &[("a", "d1", 40)])],
            ..Stage::default()
        },
        Stage {
            what: "a step in `b` made `e1` due at 1",
            facts: vec![due_at("b", "e1", 1)],
            asks: vec![ask(100, 100, &[("b", "e1", 1), ("a", "d1", 40)])],
            ..Stage::default()
        },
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

/// Returns the item a question reads on after, where it names one.
fn cursor(question: &Ask) -> Option<Due> {
    question.after.map(|(s, about, at)| Due {
        space: space(s),
        about: id(about),
        at: Time(at),
    })
}

/// Holds an answer against what a right store gives to a question, in its order exactly, from the
/// start as after an item: the port gives the list in one order, and a reader reads on from the
/// last item of a page by that order, so a page cut among items due at one time must end at the
/// item that order puts last.
pub(crate) fn judged(which: &str, found: &[Due], question: &Ask) -> Result<(), String> {
    judge::equal(which, &found, &answer(question).as_slice())
}

/// Carries a plan out on a store: each stage's facts moved by one step in each space they name,
/// or refused; its signals kept in order, each read back; and each question asked twice, since
/// nothing reserves an item, and, where its answer is whole, of each space the plan names by
/// due time.
pub(crate) async fn carried<S: Ledger + Beside + Courier>(
    store: &S,
    era: Era,
    time: Time,
    plan: &[Stage],
) -> Result<(), String> {
    let mut heads: BTreeMap<&str, Bookmark> = BTreeMap::new();
    let mut named: Vec<&str> = plan
        .iter()
        .flat_map(|stage| stage.facts.iter().map(|timed| timed.space))
        .collect();
    named.sort_unstable();
    named.dedup();
    for (n, stage) in (0_u64..).zip(plan) {
        let mut spaces: Vec<&str> = stage.facts.iter().map(|timed| timed.space).collect();
        spaces.sort_unstable();
        spaces.dedup();
        for name in spaces {
            let on = heads.get(name).copied().unwrap_or(EMPTY);
            moved_in(store, era, time, stage, name, on, n).await?;
            if !stage.refused {
                heads.insert(name, after(on, stage));
            }
        }
        for signal in &stage.signals {
            kept(store, Time(time.0.saturating_add(n)), signal, stage.what).await?;
        }
        for question in &stage.asks {
            asked_twice(store, question, stage.what, &named).await?;
        }
    }
    Ok(())
}

/// Keeps one signal of a stage, decided at its bookmark, and reads its value back.
async fn kept<B: Beside>(store: &B, time: Time, signal: &Beat, what: &str) -> Result<(), String> {
    let value = Kept {
        at: time,
        value: b"beat".to_vec(),
        due: signal.due.map(Time),
    };
    let (s, about) = (space(signal.space), id(signal.id));
    let decided = at(signal.decided.0, signal.decided.1);
    let keeping = store
        .keep(&s, signal.kind, &about, value.clone(), decided)
        .await;
    answered("keep", keeping)?;
    let last = answered("signal", store.signal(&s, signal.kind, &about).await)?;
    let which = format!("the last value of `{}` once {what}", signal.id);
    judge::equal(&which, &last, &Some(value))
}

/// Asks one question twice, and, where its answer is whole, from the start and short of its
/// limit, reads each space named by due time.
async fn asked_twice<S: Ledger + Courier>(
    store: &S,
    question: &Ask,
    what: &str,
    named: &[&str],
) -> Result<(), String> {
    for asking in ["", ", asked again"] {
        let which = format!(
            "what is due by {}, after {:?}, at most {}, once {what}{asking}",
            question.by, question.after, question.limit
        );
        let after = cursor(question);
        let found = store
            .due(Time(question.by), after.as_ref(), question.limit)
            .await;
        judged(&which, &answered("due", found)?, question)?;
    }
    if question.due.len() >= question.limit || question.after.is_some() {
        return Ok(());
    }
    for name in named {
        let rows: Vec<(&str, &[u8])> = question
            .due
            .iter()
            .filter(|(s, _, _)| s == name)
            .map(|(_, about, _)| (*about, about.as_bytes()))
            .collect();
        found(store, &space(name), By::Due(Time(question.by)), &rows)
            .await
            .map_err(|broken| format!("{broken}, once {what}"))?;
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
    let place = after(on, stage);
    let made = vec![entry(place, time.0, &author("p"), &made, b"due")];
    let answer = commit(store, step(&s, era, on, made, facts)).await;
    if stage.refused {
        judge::refused(&answer, Error::IdRecorded)
    } else {
        judge::landed(&answer, place)
    }
}

#[cfg(test)]
mod tests;
