// SPDX-License-Identifier: Apache-2.0
//! The kit's `ask` and `answer` in the kernel's words: an ask, to one seat, with its expected set,
//! its escalation, its line, its deadline, its default, its turn and the budget it states; an
//! addition to an ask, by an `ask` naming its set; and an answer, of a task or of an ask, with the
//! kind it states. A member is a seat as `<role>/<point>`, or any other name, which is no seat.

use kernel::acts::{Answering, Asking, Stated};
use kernel::saying::ask::{Addition, Answer, Ask, Member};
use kernel::shape::ledger::{Digest, Name, Space, Time};
use serde_json::{Map, Value};

use super::send::{budget, closing, turn};
use super::{beyond, id, seat};
use crate::names::canonical;

/// An `ask`: of one seat, with its expected set, its escalation and its line; or, where it names a
/// set, an addition of the members it adds.
pub fn ask(step: &Map<String, Value>, space: &Space) -> Result<Stated, String> {
    if let Some(set) = step.get("set") {
        beyond(step, &["set", "add"])?;
        let added = step
            .get("add")
            .ok_or_else(|| "an addition to an ask that adds nothing".to_owned())?;
        return Ok(Stated::Ask(Asking::Addition(Addition {
            set: id(set)?,
            members: members(added, space)?,
        })));
    }
    beyond(
        step,
        &[
            "to",
            "content",
            "expected",
            "escalation",
            "line",
            "deadline",
            "default",
            "turn",
            "budget",
        ],
    )?;
    let to = step
        .get("to")
        .and_then(|value| seat(value, space))
        .ok_or_else(|| "an ask to no seat".to_owned())?;
    let content = step
        .get("content")
        .map(canonical)
        .ok_or_else(|| "an ask with no content".to_owned())?;
    let closing = closing(step)?.ok_or_else(|| "an ask with no line".to_owned())?;
    Ok(Stated::Ask(Asking::Ask(Ask {
        to,
        content: Digest(content),
        expected: members(
            step.get("expected")
                .ok_or_else(|| "an ask with no expected set".to_owned())?,
            space,
        )?,
        escalation: match step.get("escalation") {
            None => Vec::new(),
            Some(value) => members(value, space)?,
        },
        line: closing.line,
        deadline: match step.get("deadline") {
            None => None,
            Some(value) => Some(Time(
                value
                    .as_u64()
                    .ok_or_else(|| format!("the deadline `{value}`"))?,
            )),
        },
        default: closing.default,
        turn: turn(step)?,
        budget: match step.get("budget") {
            None => Vec::new(),
            Some(value) => budget(value).ok_or_else(|| format!("the budget `{value}`"))?,
        },
    })))
}

/// The members a list names, in its order: each a seat as `<role>/<point>`, or a name that is no
/// seat.
fn members(value: &Value, space: &Space) -> Result<Vec<Member>, String> {
    value
        .as_array()
        .ok_or_else(|| format!("the members `{value}`"))?
        .iter()
        .map(|one| match (seat(one, space), one.as_str()) {
            (Some(found), _) => Ok(Member::Seat(found)),
            (None, Some(name)) => Ok(Member::Name(Name(name.to_owned()))),
            (None, None) => Err(format!("the member `{one}`")),
        })
        .collect()
}

/// An `answer`, by the field `to`: of a task where it states no kind, which the driver reads as an
/// answer of an ask where the space holds a set under that id; and of an ask where it states one.
pub fn answer(step: &Map<String, Value>) -> Result<Stated, String> {
    beyond(step, &["to", "kind"])?;
    let to = id(step
        .get("to")
        .ok_or_else(|| "an answer to nothing".to_owned())?)?;
    Ok(Stated::Answer(match step.get("kind") {
        None => Answering::Task(to),
        Some(Value::String(kind)) => Answering::Set(Answer {
            set: to,
            kind: Name(kind.clone()),
        }),
        Some(kind) => return Err(format!("the kind `{kind}`")),
    }))
}

#[cfg(test)]
mod tests;
