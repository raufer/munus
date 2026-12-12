// SPDX-License-Identifier: Apache-2.0
//! A floor: how many of the conformance vectors pass through one driver, as the file that names
//! them says; and the first rung's part of a floor, counted by vector and by scenario over the
//! vectors in the first rung's slice. The kit reads the floors; the replayers write and hold them.
//!
//! A vector is in the **first rung's slice** when every step is of a form the first rung's
//! messaging makes: a rule that declares a role or a limit; a `take`, `send`, `answer`,
//! `release`, `refuse`, `attend` or `cancel`; a `pull`, `cursor` or `heartbeat`; or a `time`,
//! `courier`, `door`, `card`, `reply` or `unsent` step; and every send names one seat and states
//! none of the fields of a wider send ([`WIDER`]). So judged records, sets, gates, grants and
//! plans are out. The rule reads a step's act and fields, not the journeys: a send that names a
//! `parent` or a `reply_by`, and a take that states `amend`, stay in the slice though no journey
//! makes them yet, since they are forms of the first rung's messaging that its journeys will
//! reach. A vector whose head names no scenario, or a line of which is not JSON, is a failure to
//! read ([`Unread`]), never counted in or out.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

/// How many vectors pass, of how many there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Floor {
    /// The vectors that pass.
    pub passed: usize,
    /// The vectors there are.
    pub of: usize,
}

/// The first rung's part of a floor: its vectors in the slice, and its scenarios, each counted
/// as passing where every one of its vectors in the slice passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slice {
    /// The vectors in the slice that pass, of those in the slice.
    pub vectors: Floor,
    /// The scenarios of the slice whose every vector passes, of the scenarios in the slice.
    pub scenarios: Floor,
}

/// The floors the scoreboard reports beside the journeys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Floors {
    /// The vectors that pass against the kernel's driver.
    pub kernel: Floor,
    /// The vectors that pass through the machine.
    pub machine: Floor,
    /// The first rung's part of the machine's floor, where it was counted.
    pub first_rung: Option<Slice>,
}

/// The acts of the first rung's journeys.
const ACTS: [&str; 7] = [
    "take", "send", "answer", "release", "refuse", "attend", "cancel",
];

/// What a rule of the first rung's journeys declares.
const RULES: [&str; 2] = ["role", "limit"];

/// The signals of the first rung's journeys.
const SIGNALS: [&str; 3] = ["pull", "cursor", "heartbeat"];

/// The other steps of the first rung's journeys.
const STEPS: [&str; 6] = ["time", "courier", "door", "card", "reply", "unsent"];

/// The fields of a wider send than the first rung's: copies, sets, gates, budgets, plans, grants,
/// capacities, asserted values, synopses and declared kinds.
pub const WIDER: [&str; 14] = [
    "copies", "line", "gate", "budget", "plan", "grant", "capacity", "expires", "asserted",
    "synopsis", "rest", "default", "kind", "fields",
];

/// Returns how many names a floor's file holds: each line that is neither blank nor a comment.
#[must_use]
pub fn names(text: &str) -> usize {
    listed(text).len()
}

/// Returns the names a floor's file holds: each line that is neither blank nor a comment.
#[must_use]
pub fn listed(text: &str) -> BTreeSet<&str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

/// Why a vector could not be read for the first rung's slice.
#[derive(Debug)]
pub enum Unread {
    /// A line of it is not JSON.
    NotJson(serde_json::Error),
    /// It has no head, or its head names no scenario it was recorded from.
    NoScenario,
}

/// Returns whether one step of a vector is one the first rung's journeys make.
fn in_rung(step: &Map<String, Value>) -> bool {
    let word = |key: &str| step.get(key).and_then(Value::as_str).unwrap_or_default();
    match word("do") {
        "act" => match word("act") {
            "rule" => RULES.contains(&word("declares")),
            "send" => {
                step.get("to").is_some_and(Value::is_string)
                    && !WIDER.iter().any(|field| step.contains_key(*field))
            }
            act => ACTS.contains(&act),
        },
        "signal" => SIGNALS.contains(&word("signal")),
        other => STEPS.contains(&other),
    }
}

/// Returns a step's inputs: its line up to what it expects, which a step states last, so that
/// what it expects, the most of the line, is never read; the whole line where that does not
/// read as JSON.
fn inputs(line: &str) -> Result<Map<String, Value>, serde_json::Error> {
    if let Some((before, _)) = line.split_once(r#","expect":"#)
        && let Ok(step) = serde_json::from_str(&format!("{before}}}"))
    {
        return Ok(step);
    }
    serde_json::from_str(line)
}

/// Returns the scenario a vector was recorded from, where the vector, the text of its file, is in
/// the first rung's slice; none where it is not.
///
/// # Errors
///
/// [`Unread::NoScenario`] where the vector has no head or its head names no scenario, and
/// [`Unread::NotJson`] where a line it reads is not JSON.
pub fn first_rung(vector: &str) -> Result<Option<String>, Unread> {
    let mut lines = vector.lines().filter(|line| !line.trim().is_empty());
    let head = lines.next().ok_or(Unread::NoScenario)?;
    let head: Map<String, Value> = serde_json::from_str(head).map_err(Unread::NotJson)?;
    let scenario = (head.get("scenario").and_then(Value::as_str)).ok_or(Unread::NoScenario)?;
    for line in lines {
        if !in_rung(&inputs(line).map_err(Unread::NotJson)?) {
            return Ok(None);
        }
    }
    Ok(Some(scenario.to_owned()))
}

/// Returns the first rung's part of the floor that `passed` names, over `vectors`, each a
/// vector's name and the text of its file.
///
/// # Errors
///
/// [`Unread`], where a vector cannot be read, as [`first_rung`] says.
pub fn slice<'a>(
    vectors: impl IntoIterator<Item = (&'a str, &'a str)>,
    passed: &BTreeSet<&str>,
) -> Result<Slice, Unread> {
    let judged = (vectors.into_iter())
        .map(|(name, text)| Ok((name, first_rung(text)?)))
        .collect::<Result<Vec<_>, Unread>>()?;
    Ok(tally(judged, passed))
}

/// Returns the first rung's part of the floor that `passed` names, over vectors already judged by
/// [`first_rung`], each its name and the scenario it gave, none for a vector outside the slice; so
/// a caller may judge many vectors at once and count them after, as [`slice()`] would.
#[must_use]
pub fn tally<'a>(
    judged: impl IntoIterator<Item = (&'a str, Option<String>)>,
    passed: &BTreeSet<&str>,
) -> Slice {
    let mut counted = Floor { passed: 0, of: 0 };
    let mut scenarios: BTreeMap<String, bool> = BTreeMap::new();
    for (name, scenario) in judged {
        let Some(scenario) = scenario else {
            continue;
        };
        let holds = passed.contains(name);
        counted.of += 1;
        counted.passed += usize::from(holds);
        let every = scenarios.entry(scenario).or_insert(true);
        *every = *every && holds;
    }
    Slice {
        vectors: counted,
        scenarios: Floor {
            passed: scenarios.values().filter(|every| **every).count(),
            of: scenarios.len(),
        },
    }
}
