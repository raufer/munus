// SPDX-License-Identifier: Apache-2.0
//! The floor held against the change's base: a pass leaves it only when no vector holds its
//! steps and a commit says why, or when its name stays held to steps recorded again in place.
//!
//! Each name the base's floor held whose vector the change modifies or deletes, or that the
//! floor no longer names, is judged by its steps at the base ([`super::steps`]), whether or not
//! it left:
//!
//! 1. a vector of the kit now holds those steps, and the floor names one: it holds, and where
//!    the name left, a note says which vector holds its steps;
//! 2. vectors hold them and the floor names none: a finding that names them, whatever the
//!    commits say, so that a pass never moves to a name the floor does not hold;
//! 3. no vector holds them: a pass has ended, and that is a finding unless the name's file was
//!    recorded again in its place (its steps now are not those of another vector the change
//!    modifies or deletes, so nothing moved in) and the floor still names it, so that the
//!    replayer holds the name to its new steps; or a `Test-Change` trailer of the branch names
//!    the name's test at the base, with a reason, which a note then says. A trailer names the
//!    test as the job `kept` reads a lost test's ([`named`]): by its parametrised id, which
//!    answers that case, or by its function, which answers every case of it. `TEST-016` reads
//!    a test at its source, by its function alone, so the line that names the function is the
//!    one that answers both.
//!
//! A name the floor still names whose file was recorded again in its place with other steps is
//! held to those steps, which may be fewer: a note names each, under rule 1 as under rule 3.
//!
//! A name whose vector the base did not hold is not judged: the base's own replay found it.

use std::collections::{BTreeMap, BTreeSet};

use crate::ci::kept::named::named;
use crate::finding::Finding;
use crate::known::branch::{self, Named, TEST_CHANGE, Trailer};
use crate::map::table::quoted;

use super::steps::Recorded;
use super::{LINT, PASSED, VECTORS};

/// What the floor and the kit hold at the base and now.
#[derive(Clone, Copy, Debug)]
pub struct Sides<'a> {
    /// The names of the floor at the base.
    pub floor_then: &'a BTreeSet<String>,
    /// The names of the floor now.
    pub floor_now: &'a BTreeSet<String>,
    /// The name of each vector whose file the change adds, modifies or deletes.
    pub changed: &'a BTreeSet<String>,
    /// What each of those that the base held recorded at the base, by name.
    pub then: &'a BTreeMap<String, Recorded>,
    /// What each vector of the kit records now, by name.
    pub now: &'a BTreeMap<String, Recorded>,
}

/// What judging the floor gives: its findings, and the notes on the names that left it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Judged {
    /// The findings.
    pub findings: Vec<Finding>,
    /// One sentence for each name that left, whose pass ended, or that is held to steps recorded
    /// again in its place, and holds.
    pub notes: Vec<String>,
}

/// Returns the names of `floor_then` that are judged: each whose vector is in `changed`, or that
/// `floor_now` does not hold.
#[must_use]
pub fn names<'a>(
    floor_then: &'a BTreeSet<String>,
    floor_now: &BTreeSet<String>,
    changed: &BTreeSet<String>,
) -> Vec<&'a str> {
    floor_then
        .iter()
        .filter(|name| changed.contains(*name) || !floor_now.contains(*name))
        .map(String::as_str)
        .collect()
}

/// Returns what the floor gives against the base, for `sides`, where `trailers` are the
/// trailers of the branch's commits.
#[must_use]
pub fn judge(sides: &Sides<'_>, trailers: &[Trailer]) -> Judged {
    let mut holders: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (name, recorded) in sides.now {
        if let Some(steps) = &recorded.steps {
            holders.entry(steps).or_default().push(name);
        }
    }
    let mut judged = Judged::default();
    for name in names(sides.floor_then, sides.floor_now, sides.changed) {
        // An unchanged vector records now what it recorded at the base.
        let then = match sides.then.get(name) {
            Some(recorded) => recorded,
            None if !sides.changed.contains(name) => match sides.now.get(name) {
                Some(recorded) => recorded,
                None => continue,
            },
            None => continue,
        };
        let mut held: Vec<&str> = then
            .steps
            .as_deref()
            .and_then(|steps| holders.get(steps))
            .cloned()
            .unwrap_or_default();
        // An unchanged vector holds its own steps, even a file that holds none.
        if !sides.changed.contains(name) && !held.contains(&name) {
            held.push(name);
            held.sort_unstable();
        }
        let held = held.as_slice();
        let named: Vec<&str> = held
            .iter()
            .copied()
            .filter(|holder| sides.floor_now.contains(*holder))
            .collect();
        if !named.is_empty() {
            if !sides.floor_now.contains(name) {
                let verb = if named.len() == 1 { "holds" } else { "hold" };
                judged.notes.push(format!(
                    "`{name}` left `{PASSED}`, and {}, which it names, {verb} its steps.",
                    quoted(&named)
                ));
            } else if !held.contains(&name) && in_its_place(name, sides) {
                judged.notes.push(recorded_again(name));
            }
        } else if !held.is_empty() {
            judged.findings.push(unnamed(name, held, sides));
        } else {
            ended(name, then, sides, trailers, &mut judged);
        }
    }
    judged
}

/// Judges `name`, whose steps at the base, `then`, no vector holds now.
fn ended(
    name: &str,
    then: &Recorded,
    sides: &Sides<'_>,
    trailers: &[Trailer],
    judged: &mut Judged,
) {
    let in_place = in_its_place(name, sides);
    if in_place && sides.floor_now.contains(name) {
        judged.notes.push(recorded_again(name));
        return;
    }
    let named = then
        .test
        .as_deref()
        .map(|test| (test, named(trailers, test)));
    if let Some((test, Named::WithReason)) = named {
        judged.notes.push(format!(
            "The pass of `{name}` ended, which a `{TEST_CHANGE}` trailer that names its test `{test}` answers: no vector holds its steps."
        ));
        return;
    }
    let why = if in_place {
        "it was recorded again in its place with other steps, and the file names it no longer"
            .to_owned()
    } else if sides.now.contains_key(name) {
        format!("`{VECTORS}/{name}.jsonl` holds steps that another vector held at the base")
    } else {
        "its file is gone".to_owned()
    };
    let (tail, fix) = match named {
        Some((test, answer)) => (
            format!(
                "its test is `{test}`, and {}",
                branch::unanswered(answer, TEST_CHANGE).unwrap_or_default()
            ),
            if in_place {
                format!(
                    "Name it again, so that it is held to its new steps, or add the trailer `{TEST_CHANGE}: {test} <reason>` to the last paragraph of a commit's message on the branch, saying why the pass ends"
                )
            } else {
                format!(
                    "Keep its steps under a name the file names, or add the trailer `{TEST_CHANGE}: {test} <reason>` to the last paragraph of a commit's message on the branch, saying why the pass ends"
                )
            },
        ),
        None => (
            "its head names no test of the model".to_owned(),
            "Keep its steps under a name the file names".to_owned(),
        ),
    };
    judged.findings.push(Finding::new(
        LINT,
        PASSED,
        1,
        &format!(
            "The vector `{name}` was named at the base, and no vector holds its steps now: {why}; {tail}"
        ),
        &fix,
    ));
}

/// Returns whether the file of `name` was recorded again in its place: the kit holds it now, and
/// its steps now are not those that another vector the change modifies or deletes held at the
/// base, so nothing moved in.
fn in_its_place(name: &str, sides: &Sides<'_>) -> bool {
    let Some(now) = sides.now.get(name) else {
        return false;
    };
    let moved_in = now.steps.as_deref().is_some_and(|steps| {
        sides
            .then
            .iter()
            .any(|(other, recorded)| other != name && recorded.steps.as_deref() == Some(steps))
    });
    !moved_in
}

/// Returns the note on `name`, which the floor still names and whose file was recorded again in
/// its place with other steps.
fn recorded_again(name: &str) -> String {
    format!(
        "`{name}` was recorded again in its place with other steps, and `{PASSED}` names it, so it is held to those steps."
    )
}

/// The finding of `name`, whose steps at the base `held` hold now, none of them named.
fn unnamed(name: &str, held: &[&str], sides: &Sides<'_>) -> Finding {
    if held == [name] && !sides.changed.contains(name) {
        return Finding::new(
            LINT,
            PASSED,
            1,
            &format!(
                "The vector `{name}` was named at the base, and the file names it no longer, while `{VECTORS}/{name}.jsonl` still holds it"
            ),
            "Name it again: a vector that passed stays passed, and its pass leaves the file only when no vector holds its steps",
        );
    }
    let which = if held.len() == 1 { "it" } else { "one of them" };
    Finding::new(
        LINT,
        PASSED,
        1,
        &format!(
            "The vector `{name}` was named at the base, and its steps are now recorded as {}, which the file does not name",
            quoted(held)
        ),
        &format!(
            "Name {which} in the file, and mend the kernel where it does not pass: a vector that passed stays passed, under whatever name it is recorded"
        ),
    )
}
