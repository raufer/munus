// SPDX-License-Identifier: Apache-2.0
//! One walk from a seed: the model draws each step and says what it observed, and the walk
//! replays the vector so far with that step against the kernel, from the start, and answers.
//!
//! The model speaks JSON lines. Asked `{"walk": {"seed": s, "steps": n}}`, it gives a vector's
//! head and then its first step; to each step the walk answers `{"kept": true}`, with
//! `"unread"`, the queries of the reads it leaves unread, where there are some, or
//! `{"withdrawn": true}`, and the model gives its next step, or `{"end": true}`. In place of a
//! step, the model may give `{"known": clause}`: a step on which an implementation that keeps to
//! the text answers otherwise than the model, by a ruling on the text; it is counted by its
//! clause, withdrawn, and never walked. A walk that differs asks nothing more: the next `walk`
//! starts afresh.
//!
//! A stop as not built is the driver's declared boundary, by a step's form or by the state it
//! meets: the walk judges what the kernel answers and counts what it does not. So a read the
//! driver stops at the newest step is left unread, whether that step states it first or an
//! earlier step stated and answered it; the second is counted apart, by its words, so that a
//! read that stops being answered shows in the notes of a run that found no difference. A read
//! answered before and left unread is taken out of every line the walk kept, which then replay
//! without it, and the model never states it again. So a read left unread by the state is not
//! read again in that walk even if the state comes back to one its reader can read: the walk
//! loses that read's reach from that step to its end. A replay of the lines kept that stops at an
//! earlier step stays a difference: those lines no longer replay.
//!
//! A read whose query uses a name that only a read left unread bound, as an answer's message is
//! named by the head it is served to and by no entry (§1.1), can no longer be asked: it is left
//! unread with it, counted under its own words, and named to the model.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use crate::driver::Fault;
use crate::form::{self, Query, Vector};
use crate::replay::Replayed;

/// The model, as the walk speaks to it: one line said, one line heard.
pub trait Model {
    /// Says one line to the model.
    ///
    /// # Errors
    ///
    /// A [`Fault`] where the model cannot be reached.
    fn say(&mut self, line: &Value) -> Result<(), Fault>;

    /// Hears the model's next line.
    ///
    /// # Errors
    ///
    /// A [`Fault`] where the model cannot be reached or its line is not JSON.
    fn hear(&mut self) -> Result<Value, Fault>;
}

/// What a walk withdrew and left unread, each counted by what the kernel has not built, and the
/// steps it kept.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Census {
    /// The steps kept.
    pub kept: u64,
    /// The steps withdrawn, by what was not built.
    pub withdrawn: BTreeMap<String, u64>,
    /// The reads left unread that the step stopped at stated first, by what was not built.
    pub unread: BTreeMap<String, u64>,
    /// The reads left unread that an earlier step had stated and answered, by what was not built.
    pub answered: BTreeMap<String, u64>,
    /// The steps the model gave as known differences, by their clause, never walked.
    pub known: BTreeMap<String, u64>,
}

impl Census {
    /// Adds `other` to this census.
    pub fn add(&mut self, other: &Self) {
        self.kept = self.kept.saturating_add(other.kept);
        for (mine, theirs) in [
            (&mut self.withdrawn, &other.withdrawn),
            (&mut self.unread, &other.unread),
            (&mut self.answered, &other.answered),
            (&mut self.known, &other.known),
        ] {
            for (what, count) in theirs {
                let held = mine.entry(what.clone()).or_default();
                *held = held.saturating_add(*count);
            }
        }
    }
}

/// How a walk ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// It ran to its end with no difference.
    Walked,
    /// It differed: at the vector's line, where, and what was expected and what came.
    Differed {
        /// The line of the vector it differed at.
        line: usize,
        /// Where: the step, and the observation or read.
        at: String,
        /// What the model gave, and what the kernel gave.
        why: String,
    },
}

/// A walk: its lines, the vector it made, the step it differed at among them, how it ended,
/// and its census.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Walked {
    /// Its lines, the head first, the step it differed at last where it differed.
    pub lines: Vec<Value>,
    /// How it ended.
    pub ended: Ended,
    /// What it withdrew and left unread.
    pub census: Census,
}

/// What the walk does with one step the model gave.
enum Answer {
    Kept(Vec<Value>),
    Withdrawn,
    Differed(Ended),
}

/// Walks `steps` steps from `seed` with `model`, each replayed by `judge` with every line kept
/// before it.
///
/// # Errors
///
/// A [`Fault`] where the model cannot be reached, or gives a line that is not in the kit's form.
pub fn walk(
    model: &mut impl Model,
    judge: &mut impl FnMut(&Vector) -> Replayed,
    seed: u64,
    steps: u64,
) -> Result<Walked, Fault> {
    model.say(&json!({"walk": {"seed": seed, "steps": steps}}))?;
    let mut lines = vec![model.hear()?];
    let mut census = Census::default();
    loop {
        let mut candidate = model.hear()?;
        if candidate.get("end").is_some() {
            return Ok(Walked {
                lines,
                ended: Ended::Walked,
                census,
            });
        }
        if let Some(clause) = candidate.get("known").and_then(Value::as_str) {
            count(&mut census.known, clause);
            model.say(&json!({"withdrawn": true}))?;
            continue;
        }
        match answer(&mut lines, &mut candidate, judge, &mut census)? {
            Answer::Kept(unread) => {
                lines.push(candidate);
                census.kept = census.kept.saturating_add(1);
                let mut said = Map::new();
                said.insert("kept".to_owned(), Value::Bool(true));
                if !unread.is_empty() {
                    said.insert("unread".to_owned(), Value::Array(unread));
                }
                model.say(&Value::Object(said))?;
            }
            Answer::Withdrawn => model.say(&json!({"withdrawn": true}))?,
            Answer::Differed(ended) => {
                lines.push(candidate);
                return Ok(Walked {
                    lines,
                    ended,
                    census,
                });
            }
        }
    }
}

/// Replays the lines kept with `candidate` and decides what becomes of it. A read not built at
/// the step that first states it is taken out of the candidate, and the candidate replayed again.
fn answer(
    lines: &mut [Value],
    candidate: &mut Value,
    judge: &mut impl FnMut(&Vector) -> Replayed,
    census: &mut Census,
) -> Result<Answer, Fault> {
    let mut unread = Vec::new();
    loop {
        let vector = vector(lines, candidate)?;
        let step = vector.steps.len();
        match judge(&vector) {
            Replayed::Passed { .. } => return Ok(Answer::Kept(unread)),
            Replayed::Failed { line, mismatch } => {
                return Ok(Answer::Differed(Ended::Differed {
                    line,
                    at: mismatch.at,
                    why: mismatch.why,
                }));
            }
            Replayed::OutOfScope {
                line,
                at,
                not_built,
            } => {
                let here = format!("step {step}");
                // A space whose settings the kernel has not built withdraws each step drawn in it.
                if at == here || at == "new" {
                    count(&mut census.withdrawn, &not_built);
                    return Ok(Answer::Withdrawn);
                }
                let Some(query) = at
                    .strip_prefix(&format!("{here} read "))
                    .and_then(|query| serde_json::from_str::<Value>(query).ok())
                else {
                    return Ok(Answer::Differed(Ended::Differed {
                        line,
                        at,
                        why: format!("an earlier step, kept before, is now not built: {not_built}"),
                    }));
                };
                if unread.contains(&query) {
                    return Err(Fault(format!(
                        "the read {query} is left unread, and the replay still asks it"
                    )));
                }
                let before = unbound(lines, candidate);
                if stated(lines, &query).is_some() {
                    for kept in lines.iter_mut() {
                        unstate(kept, &query);
                    }
                    unstate(candidate, &query);
                    count(&mut census.answered, &not_built);
                    unread.push(query);
                    unread_beside(lines, candidate, &before, census, &mut unread);
                    continue;
                }
                if !unstate(candidate, &query) {
                    return Err(Fault(format!(
                        "the read {query} is not built, and the step does not state it"
                    )));
                }
                count(&mut census.unread, &not_built);
                unread.push(query);
                unread_beside(lines, candidate, &before, census, &mut unread);
            }
        }
    }
}

/// Leaves unread each read of the lines kept and of `candidate` whose query uses a name that only
/// a read just left unread bound: one that [`unbound`] finds now and did not find `before`. Each is
/// taken out of every line and named to the model, and counted under its own words: as answered
/// before where a line kept states it, and else as stated first at the step.
fn unread_beside(
    lines: &mut [Value],
    candidate: &mut Value,
    before: &[Value],
    census: &mut Census,
    unread: &mut Vec<Value>,
) {
    for query in unbound(lines, candidate) {
        if before.contains(&query) || unread.contains(&query) {
            continue;
        }
        let counts = if stated(lines, &query).is_some() {
            &mut census.answered
        } else {
            &mut census.unread
        };
        let kind = Query::try_from(query.clone())
            .map_or_else(|_| query.to_string(), |read| read.kind().to_owned());
        count(
            counts,
            &format!("read {kind}: a name that only a read left unread bound"),
        );
        for kept in lines.iter_mut() {
            unstate(kept, &query);
        }
        unstate(candidate, &query);
        unread.push(query);
    }
}

/// The reads of the lines kept and of `candidate`, in their order, whose query uses a name that
/// nothing before it binds, as a replay binds names: at a name's first place in a step's
/// observation, or in the answer of a read the replay asks before it. A step's observation is
/// compared before its reads, and a read whose query uses a name not bound binds nothing.
fn unbound(lines: &[Value], candidate: &Value) -> Vec<Value> {
    let mut bound = BTreeSet::new();
    let mut found = Vec::new();
    for line in lines.iter().chain(std::iter::once(candidate)) {
        if let Some(expect) = line.get("expect").and_then(Value::as_object) {
            for (part, observed) in expect {
                if part != "reads" {
                    names(observed, &mut bound);
                }
            }
        }
        for read in reads(line) {
            let query = read.get("read").cloned().unwrap_or(Value::Null);
            let mut used = BTreeSet::new();
            names(&query, &mut used);
            if !used.is_subset(&bound) {
                if !found.contains(&query) {
                    found.push(query);
                }
            } else if let Some(answer) = read.get("answer") {
                names(answer, &mut bound);
            }
        }
    }
    found
}

/// Adds each name in `value` to `found`, wherever it is, by the one rule of what a name is.
fn names(value: &Value, found: &mut BTreeSet<String>) {
    if let Some(name) = crate::names::name(value) {
        found.insert(name.to_owned());
        return;
    }
    match value {
        Value::Array(items) => {
            for item in items {
                names(item, found);
            }
        }
        Value::Object(fields) => {
            for field in fields.values() {
                names(field, found);
            }
        }
        Value::String(_) | Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Counts one more of `what`.
fn count(counts: &mut BTreeMap<String, u64>, what: &str) {
    let held = counts.entry(what.to_owned()).or_default();
    *held = held.saturating_add(1);
}

/// The vector of the lines kept and `candidate`, read as the replayer reads a file.
fn vector(lines: &[Value], candidate: &Value) -> Result<Vector, Fault> {
    let mut text = String::new();
    for line in lines.iter().chain(std::iter::once(candidate)) {
        text.push_str(&line.to_string());
        text.push('\n');
    }
    form::read(&text).map_err(|refused| {
        Fault(format!(
            "the model gave a line not in the kit's form, at line {}: {}",
            refused.line, refused.what
        ))
    })
}

/// The read named `query` in a step's `expect`.
fn reads(line: &Value) -> impl Iterator<Item = &Value> {
    line.get("expect")
        .and_then(|expect| expect.get("reads"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// The step of the lines kept that first stated the read `query`, if one did.
fn stated(lines: &[Value], query: &Value) -> Option<u64> {
    lines.iter().skip(1).find_map(|line| {
        reads(line)
            .any(|read| read.get("read") == Some(query))
            .then(|| line.get("step").and_then(Value::as_u64))
            .flatten()
    })
}

/// Takes the read `query` out of the step `candidate`; whether it stated it.
fn unstate(candidate: &mut Value, query: &Value) -> bool {
    let Some(listed) = candidate
        .get_mut("expect")
        .and_then(|expect| expect.get_mut("reads"))
        .and_then(Value::as_array_mut)
    else {
        return false;
    };
    let before = listed.len();
    listed.retain(|read| read.get("read") != Some(query));
    listed.len() < before
}
