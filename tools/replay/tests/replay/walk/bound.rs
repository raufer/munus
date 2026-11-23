// SPDX-License-Identifier: Apache-2.0
//! A read whose name only another read binds, as an answer's message, which no entry names and
//! the head it is served to binds (§1.1): kept and compared while that read stands, and left
//! unread with it, counted under its own words, where the walk leaves that read unread.

use std::collections::{BTreeMap, VecDeque};

use replay::driver::Fault;
use replay::form::Vector;
use replay::replay::Replayed;
use replay::walk::checked::Laws;
use replay::walk::live::{Ended, Model, walk};
use serde_json::{Value, json};

use crate::walk::{judge, kernel_driver};

/// The census's words for a read left unread beside the read that alone bound its name.
const LEFT_BESIDE: &str = "read message: a name that only a read left unread bound";

/// The census's words for a read of what no party attends.
const ATTENDS: &str = "a thing that no party attends to read";

/// A model that gives the lines of its script in order, and keeps what it was told.
struct Script {
    lines: VecDeque<Value>,
    told: Vec<Value>,
}

impl Model for Script {
    fn say(&mut self, line: &Value) -> Result<(), Fault> {
        self.told.push(line.clone());
        Ok(())
    }

    fn hear(&mut self) -> Result<Value, Fault> {
        self.lines
            .pop_front()
            .ok_or_else(|| Fault("the script ran out".to_owned()))
    }
}

/// The lines of the replayer's own vector `text`, the model's lines as it walked them, then the
/// end.
fn script(text: &str) -> Vec<Value> {
    let mut lines: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    lines.push(json!({"end": true}));
    lines
}

/// Walks `lines` against the kernel's driver with every standing read and the fold; returns the
/// walk and what the model was told.
fn walked(lines: Vec<Value>) -> (replay::walk::live::Walked, Vec<Value>) {
    let mut script = Script {
        lines: lines.into(),
        told: Vec::new(),
    };
    let mut against =
        |vector: &Vector| -> Replayed { judge(kernel_driver(), Laws::default(), vector) };
    let walked = walk(&mut script, &mut against, 0, 60).unwrap();
    (walked, script.told)
}

/// The queries each step of `lines` states, by its number.
fn stated(lines: &[Value]) -> Vec<(u64, Vec<Value>)> {
    lines
        .iter()
        .skip(1)
        .map(|line| {
            let reads = line["expect"]["reads"]
                .as_array()
                .map_or_default(|reads| reads.iter().map(|read| read["read"].clone()).collect());
            (line["step"].as_u64().unwrap_or(0), reads)
        })
        .collect()
}

/// An answer's message, whose name the head it is served to binds, is read and compared while
/// that head is read.
///
/// Scenario: a model whose script gives the walk of p1 and p2 registering `agent/k1` and
/// `agent/k2`, p2 sending `x` to `agent/k1`, and p1 answering the task as `agent/k1`; the answer's
/// step states the head of `agent/k2`, which names the answer's message, and the read of that
/// message after it (§1.1: an answer's entry names its task alone; §4.3).
///
/// Expected behavior:
/// - the walk runs to its end with every step kept as the model gave it, the read of the
///   answer's message among them;
/// - the model is told the walk, then each of the five steps kept, with nothing unread;
/// - the census counts nothing unread.
#[test]
fn a_read_whose_name_a_read_still_stated_binds_is_kept_and_compared() {
    let given = script(include_str!(
        "../vectors/an-answer-s-message-bound-by-its-sender-s-head.jsonl"
    ));

    let (walk, told) = walked(given.clone());

    assert_eq!(walk.ended, Ended::Walked);
    assert_eq!(walk.lines, given[..given.len() - 1]);
    assert!(
        stated(&walk.lines)
            .iter()
            .any(|(step, reads)| *step == 5 && reads.contains(&json!({"message": "@message2"})))
    );
    let mut kept = vec![json!({"walk": {"seed": 0, "steps": 60}})];
    kept.extend(std::iter::repeat_n(json!({"kept": true}), 5));
    assert_eq!(told, kept);
    assert_eq!(walk.census.unread, BTreeMap::new());
    assert_eq!(walk.census.answered, BTreeMap::new());
}

/// An answer's message, whose name only the head it is served to binds, is left unread with that
/// head where the kernel finds no party to read the head by, at the step that first states both.
///
/// Scenario: a model whose script gives the walk of p1 and p2 registering `agent/k1` and
/// `agent/k2`, p2 sending `x` to `agent/k1`, p2 releasing its registration, and p1 answering the
/// task as `agent/k1`; the answer's step states the head of `agent/k2`, which nobody attends, and
/// the read of the answer's message, which no entry names (§1.1; §13).
///
/// Expected behavior:
/// - the walk runs to its end, with no difference;
/// - the model is told the answer's step kept, with unread the head of `agent/k2`, then the read
///   of the message, then the read of the task, which nobody attends either;
/// - the answer's step kept states neither the head nor the message;
/// - the census counts, as first stated at their step, the head and the task by the driver's
///   words and the message under its own; and, as answered before, the release's reads of
///   `agent/k2` and of the send's message and the task's read, by the driver's words.
#[test]
fn a_read_whose_name_only_a_read_left_unread_bound_is_left_unread_with_it() {
    let given = script(include_str!(
        "../vectors/an-answer-after-its-sender-left-its-seat.jsonl"
    ));

    let (walk, told) = walked(given);

    let head = json!({"head": "agent/k2"});
    let message = json!({"message": "@message2"});
    assert_eq!(walk.ended, Ended::Walked);
    assert_eq!(
        told.last(),
        Some(&json!({"kept": true, "unread": [head, message, {"task": "@task1"}]}))
    );
    let answered = stated(&walk.lines).pop().map_or_default(|(_, reads)| reads);
    assert!(!answered.contains(&head) && !answered.contains(&message));
    assert_eq!(
        (walk.census.unread, walk.census.answered),
        (
            BTreeMap::from([
                (format!("read head: {ATTENDS}"), 1),
                (LEFT_BESIDE.to_owned(), 1),
                (format!("read task: {ATTENDS}"), 1),
            ]),
            BTreeMap::from([
                (format!("read message: {ATTENDS}"), 1),
                (format!("read seat: {ATTENDS}"), 1),
                (format!("read task: {ATTENDS}"), 1),
            ])
        )
    );
}

/// A read whose name only the answer of a read left unread beside another bound is left unread
/// too: a chain of two.
///
/// Scenario: the walk of the answer after p2 released its registration, its answer's step stating
/// the read of the answer's message with an answer that names `@message7`, a name nothing else
/// binds, and after it a read of `@message7`; the head of `agent/k2`, the one read that binds the
/// answer's message, is left unread there, as the kernel finds no party to read it by (§1.1; §13).
///
/// Expected behavior:
/// - the walk runs to its end, with no difference;
/// - the model is told the answer's step kept, with unread the head of `agent/k2`, the read of the
///   answer's message, the read of `@message7`, then the read of the task, which nobody attends;
/// - the census counts, as first stated at their step, the two reads of a message under their own
///   words, and the head and the task by the driver's.
#[test]
fn a_read_whose_name_only_a_read_left_unread_beside_another_bound_is_left_unread_too() {
    let mut given = script(include_str!(
        "../vectors/an-answer-after-its-sender-left-its-seat.jsonl"
    ));
    let message = json!({"message": "@message2"});
    let chained = json!({"message": "@message7"});
    if let Some(reads) = given[6]["expect"]["reads"].as_array_mut() {
        for read in reads.iter_mut() {
            if read["read"] == message {
                read["answer"]["about"] = json!("@message7");
            }
        }
        reads.push(json!({"read": chained, "answer": null}));
    }

    let (walk, told) = walked(given);

    assert_eq!(walk.ended, Ended::Walked);
    assert_eq!(
        told.last(),
        Some(&json!({"kept": true, "unread": [
            {"head": "agent/k2"},
            message,
            chained,
            {"task": "@task1"}
        ]}))
    );
    assert_eq!(
        (walk.census.unread, walk.census.answered),
        (
            BTreeMap::from([
                (format!("read head: {ATTENDS}"), 1),
                (LEFT_BESIDE.to_owned(), 2),
                (format!("read task: {ATTENDS}"), 1),
            ]),
            BTreeMap::from([
                (format!("read message: {ATTENDS}"), 1),
                (format!("read seat: {ATTENDS}"), 1),
                (format!("read task: {ATTENDS}"), 1),
            ])
        )
    );
}

/// An answer's message, read and answered at its step, is left unread with the head that alone
/// binds its name where that head stops being read at a later step, and counted apart, as
/// answered before.
///
/// Scenario: a model whose script gives the walk of p1 and p2 registering `agent/k1` and
/// `agent/k2`, p2 sending `x` to `agent/k1`, p1 answering the task as `agent/k1`, which states the
/// head of `agent/k2` and the read of the answer's message, and then p2 releasing its
/// registration, after which nobody attends `agent/k2` (§1.1; §13).
///
/// Expected behavior:
/// - the walk runs to its end, with no difference;
/// - the model is told the release kept, with unread the reads of `agent/k2`, of the task and of
///   the send's message, which nobody attends, then the head of `agent/k2`, then the read of the
///   answer's message;
/// - no step kept states the head or the answer's message;
/// - the census counts all five as answered before: the answer's message under its own words, the
///   others by the driver's.
#[test]
fn a_read_answered_before_whose_name_only_a_read_left_unread_bound_is_left_unread_with_it() {
    let given = script(include_str!(
        "../vectors/an-answer-and-then-its-sender-leaves-its-seat.jsonl"
    ));

    let (walk, told) = walked(given);

    let head = json!({"head": "agent/k2"});
    let message = json!({"message": "@message2"});
    assert_eq!(walk.ended, Ended::Walked);
    assert_eq!(
        told.last(),
        Some(&json!({"kept": true, "unread": [
            {"seat": "agent/k2"},
            {"task": "@task1"},
            {"message": "@message1"},
            head,
            message
        ]}))
    );
    assert!(
        stated(&walk.lines)
            .iter()
            .all(|(_, reads)| !reads.contains(&head) && !reads.contains(&message))
    );
    assert_eq!(
        (walk.census.unread, walk.census.answered),
        (
            BTreeMap::new(),
            BTreeMap::from([
                (format!("read head: {ATTENDS}"), 1),
                (LEFT_BESIDE.to_owned(), 1),
                (format!("read message: {ATTENDS}"), 1),
                (format!("read seat: {ATTENDS}"), 1),
                (format!("read task: {ATTENDS}"), 1),
            ])
        )
    );
}

/// A read whose name an entry binds is kept and compared where a read that also binds it is left
/// unread.
///
/// Scenario: a model whose script gives the walk of p1 and p2 registering `agent/k1` and
/// `agent/k2`, p2 sending `x` to `agent/k1`, whose step states the head of `agent/k1`, naming the
/// task, before the reads of the task and of its message, which the send's entry names; then p1
/// releasing its registration, after which nobody attends `agent/k1` (§1.1: a send's entry names
/// what it made; §13).
///
/// Expected behavior:
/// - the walk runs to its end, with no difference;
/// - the model is told the release kept, with the reads of `agent/k1` and of its head unread, and
///   nothing else;
/// - the send's step kept still states the reads of the task and of its message;
/// - the census counts those two alone, as answered before, by the driver's words.
#[test]
fn a_read_whose_name_an_entry_binds_is_kept_where_another_read_of_it_is_left_unread() {
    let given = script(include_str!(
        "../vectors/a-send-and-then-its-recipient-leaves-its-seat.jsonl"
    ));

    let (walk, told) = walked(given);

    assert_eq!(walk.ended, Ended::Walked);
    assert_eq!(
        told.last(),
        Some(&json!({"kept": true, "unread": [{"seat": "agent/k1"}, {"head": "agent/k1"}]}))
    );
    let sent = stated(&walk.lines)
        .into_iter()
        .find(|(step, _)| *step == 4)
        .map_or_default(|(_, reads)| reads);
    assert!(
        sent.contains(&json!({"task": "@task1"}))
            && sent.contains(&json!({"message": "@message1"})),
        "{sent:?}"
    );
    assert_eq!(
        (walk.census.unread, walk.census.answered),
        (
            BTreeMap::new(),
            BTreeMap::from([
                (format!("read head: {ATTENDS}"), 1),
                (format!("read seat: {ATTENDS}"), 1),
            ])
        )
    );
}

/// A read whose name nothing in the walk ever bound is no read left unread by another: it stays
/// a difference.
///
/// Scenario: the walk of the answer after p2 released its registration, its answer's step stating
/// beside its own reads a read of `@message9`, a name that nothing binds; the head of `agent/k2`
/// is left unread there, as the kernel finds no party to read it by (§13: an input's name is
/// always bound by an earlier observation).
///
/// Expected behavior:
/// - the walk differs at the answer's step, at the read of `@message9`, which is used before
///   anything bound it.
#[test]
fn a_read_whose_name_nothing_bound_stays_a_difference() {
    let mut given = script(include_str!(
        "../vectors/an-answer-after-its-sender-left-its-seat.jsonl"
    ));
    if let Some(reads) = given[6]["expect"]["reads"].as_array_mut() {
        reads.push(json!({"read": {"message": "@message9"}, "answer": null}));
    }

    let (walk, _) = walked(given);

    let Ended::Differed { at, why, .. } = walk.ended else {
        panic!("the walk did not differ");
    };
    assert_eq!(
        (at, why),
        (
            "step 6 read {\"message\": \"@message9\"}".to_owned(),
            "the name @message9 is used before anything bound it".to_owned()
        )
    );
}
