// SPDX-License-Identifier: Apache-2.0
//! What the clauses judge, apart from the calls that fetch it: pure functions over what a store
//! answered, each giving what was wrong in words.
//!
//! A clause makes its calls and hands the answers here, so that each judgment is tested over
//! answers built by hand, with no store.

use std::fmt::Debug;

use kernel::shape::ledger::{Bookmark, Id, Signal, Time};
use store::{Commit, Error, Moved, Read, Recorded, Row};

use crate::fixture::{EMPTY, head_after, next, size};

/// Returns a bookmark as its generation and revision.
pub(crate) fn shown(at: Bookmark) -> String {
    format!("({}, {})", at.generation.0, at.revision.0)
}

/// Returns what a commit answered, in words.
pub(crate) fn described(answer: &Result<Commit, Error>) -> String {
    match answer {
        Ok(Commit::Landed(at)) => format!("`Landed` at {}", shown(*at)),
        Ok(Commit::Moved(Moved::Head { now })) => {
            format!("`Moved` with the head at {}", shown(*now))
        }
        Ok(Commit::Moved(Moved::Signal { changed })) => {
            format!("`Moved` on the signals {changed:?}")
        }
        Err(error) => format!("`{}`", error.code()),
    }
}

/// Holds that a commit answered what was due, and says what it answered where it did not.
fn answered(answer: &Result<Commit, Error>, due: &Result<Commit, Error>) -> Result<(), String> {
    if answer == due {
        Ok(())
    } else {
        Err(format!(
            "the commit answered {}, where {} was due",
            described(answer),
            described(due)
        ))
    }
}

/// Holds that a commit landed, at the head given.
pub(crate) fn landed(answer: &Result<Commit, Error>, at: Bookmark) -> Result<(), String> {
    answered(answer, &Ok(Commit::Landed(at)))
}

/// Holds that a commit found the head moved, and gave it as it is now.
pub(crate) fn moved_head(answer: &Result<Commit, Error>, now: Bookmark) -> Result<(), String> {
    answered(answer, &Ok(Commit::Moved(Moved::Head { now })))
}

/// Holds that a commit found these signals changed, and no other.
pub(crate) fn moved_signals(
    answer: &Result<Commit, Error>,
    changed: Vec<(Signal, Id)>,
) -> Result<(), String> {
    answered(answer, &Ok(Commit::Moved(Moved::Signal { changed })))
}

/// Holds that a commit was refused with the error given.
pub(crate) fn refused(answer: &Result<Commit, Error>, error: Error) -> Result<(), String> {
    answered(answer, &Err(error))
}

/// Holds that two values are one, and says both where they are not.
pub(crate) fn equal<T: PartialEq + Debug>(what: &str, found: &T, due: &T) -> Result<(), String> {
    if found == due {
        Ok(())
    } else {
        Err(format!("{what} is {found:?}, where {due:?} was due"))
    }
}

/// Holds that a read was made at the head given.
pub(crate) fn head(read: &Read, due: Bookmark) -> Result<(), String> {
    if read.head == due {
        Ok(())
    } else {
        Err(format!(
            "a read gave the head at {}, where {} was due",
            shown(read.head),
            shown(due)
        ))
    }
}

/// Holds that a read found exactly these rows, each once, in any order.
pub(crate) fn rows(read: &Read, due: &[(&str, &[u8])]) -> Result<(), String> {
    let mut found: Vec<(String, Vec<u8>)> = read
        .rows
        .iter()
        .map(|row| (row.id.0.clone(), row.written.clone()))
        .collect();
    let mut wanted: Vec<(String, Vec<u8>)> = due
        .iter()
        .map(|(id, written)| ((*id).to_owned(), written.to_vec()))
        .collect();
    found.sort();
    wanted.sort();
    if found == wanted {
        Ok(())
    } else {
        Err(format!(
            "a read found the rows {found:?}, where {wanted:?} were due"
        ))
    }
}

/// Holds that writers that raced on one head saw exactly one land at the revision after it,
/// and every other find the head moved to where that one landed; returns the head after.
pub(crate) fn one_landed(
    answers: &[Result<Commit, Error>],
    expected: Bookmark,
) -> Result<Bookmark, String> {
    let after = next(expected);
    let landed = answers
        .iter()
        .filter(|answer| **answer == Ok(Commit::Landed(after)))
        .count();
    let moved = answers
        .iter()
        .filter(|answer| **answer == Ok(Commit::Moved(Moved::Head { now: after })))
        .count();
    if landed == 1 && landed + moved == answers.len() {
        Ok(after)
    } else {
        let all: Vec<String> = answers.iter().map(described).collect();
        Err(format!(
            "writers that raced on the head at {} answered {all:?}, where one `Landed` at {} and \
             each other `Moved` with the head there was due",
            shown(expected),
            shown(after)
        ))
    }
}

/// Returns the number a row's bytes write, where they write one.
fn number(row: &Row) -> Option<u64> {
    String::from_utf8(row.written.clone()).ok()?.parse().ok()
}

/// Holds that a read by the workload's party saw a step whole: the facts `steps` and `size` at
/// one step, and the head at that step's end; returns the step, 0 before the first.
pub(crate) fn step_whole(read: &Read) -> Result<u64, String> {
    let fact = |name: &str| read.rows.iter().find(|row| row.id.0 == name);
    let (steps, sizes) = match (fact("steps"), fact("size"), read.rows.len()) {
        (None, None, 0) if read.head == EMPTY => return Ok(0),
        (Some(steps), Some(sizes), 2) => (number(steps), number(sizes)),
        (None | Some(_), None | Some(_), _) => (None, None),
    };
    match (steps, sizes) {
        (Some(k), Some(seen)) if seen == size(k) && read.head == head_after(k) => Ok(k),
        (Some(_) | None, Some(_) | None) => Err(format!(
            "a read by party saw the rows {:?} at the head at {}, which is no whole step",
            read.rows,
            shown(read.head)
        )),
    }
}

/// Holds that a read by the id of the first entry of workload step `k` saw it only once the
/// head stood at the end of step `k`, and not before step `k - 1` ended.
pub(crate) fn entry_seen_whole(read: &Read, k: u64) -> Result<(), String> {
    let start = head_after(k.saturating_sub(1)).revision.0;
    let end = head_after(k).revision.0;
    let at = read.head.revision.0;
    let whole = if read.rows.is_empty() {
        at <= start
    } else {
        at >= end
    };
    if whole {
        Ok(())
    } else {
        Err(format!(
            "a read at the head at {} found {} rows of the first entry of step {k}, which runs \
             from revision {} to {end}",
            shown(read.head),
            read.rows.len(),
            start + 1
        ))
    }
}

/// Holds that one read found every one of `facts` rows at one value, the step it was read at,
/// and its head at that step; returns the step, 0 before the first.
pub(crate) fn one_revision(read: &Read, facts: usize) -> Result<u64, String> {
    let values: Vec<Option<u64>> = read.rows.iter().map(number).collect();
    match values.first() {
        None if read.head == EMPTY => Ok(0),
        Some(Some(k))
            if values.len() == facts
                && values.iter().all(|value| *value == Some(*k))
                && read.head == crate::fixture::at(1, *k) =>
        {
            Ok(*k)
        }
        None | Some(Some(_) | None) => Err(format!(
            "one read at the head at {} found the values {values:?}, where {facts} rows of the \
             step at that head were due",
            shown(read.head)
        )),
    }
}

/// Holds that a chain read back whole: each entry's bytes as committed, in the order
/// committed, each naming the entry before it.
pub(crate) fn chained(committed: &[Recorded], read: &[Vec<u8>]) -> Result<(), String> {
    if committed.len() != read.len() {
        return Err(format!(
            "{} entries read back of the {} committed",
            read.len(),
            committed.len()
        ));
    }
    let mut previous = "none".to_owned();
    for (place, (entry, written)) in committed.iter().zip(read).enumerate() {
        let text = String::from_utf8(written.clone()).unwrap_or_default();
        let link = text
            .strip_prefix("entry ")
            .and_then(|rest| rest.split_once(" after "));
        match link {
            Some((id, after)) if *written == entry.written && after == previous => {
                id.clone_into(&mut previous);
            }
            Some(_) | None => {
                return Err(format!(
                    "entry {place} of the chain reads back as {text:?}, where {:?}, after \
                     `{previous}`, was committed",
                    String::from_utf8_lossy(&entry.written)
                ));
            }
        }
    }
    Ok(())
}

/// Holds that a time did not run back.
pub(crate) fn never_back(earlier: Time, later: Time) -> Result<(), String> {
    if later >= earlier {
        Ok(())
    } else {
        Err(format!(
            "the store's time ran back from {} to {}",
            earlier.0, later.0
        ))
    }
}

#[cfg(test)]
mod tests;
