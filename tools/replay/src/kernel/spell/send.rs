// SPDX-License-Identifier: Apache-2.0
//! The kit's `send` in the kernel's words: to one seat, about a fact or about nothing, with a time
//! to reply by or none, of one copy or of the copies it states, and the budget it gives.

use kernel::acts::Stated;
use kernel::saying::parent::Said;
use kernel::saying::send::Send;
use kernel::shape::ledger::{Amount, Digest, Meter, Name, Space, Time};
use serde_json::{Map, Value};

use super::{beyond, gated, id, seat};
use crate::names::canonical;

/// A `send` to one seat, about a fact or about nothing, with a time to reply by or none, of one
/// copy or of the copies it states; the gate it states is the rules' answer, spelled by
/// [`gated::gate`].
pub fn send(step: &Map<String, Value>, space: &Space) -> Result<Stated, String> {
    beyond(
        step,
        &[
            "to", "content", "deadline", "capacity", "budget", "turn", "parent", "gate", "expires",
            "about", "reply_by", "copies",
        ],
    )?;
    let to = step
        .get("to")
        .and_then(|value| seat(value, space))
        .ok_or_else(|| "a send to no one seat".to_owned())?;
    let content = step
        .get("content")
        .map(canonical)
        .ok_or_else(|| "a send with no content".to_owned())?;
    let deadline = match step.get("deadline") {
        None => None,
        Some(value) => Some(Time(
            value
                .as_u64()
                .ok_or_else(|| format!("the deadline `{value}`"))?,
        )),
    };
    Ok(Stated::Send(Send {
        to,
        content: Digest(content),
        deadline,
        expires: gated::expires(step)?,
        budget: match step.get("budget") {
            None => Vec::new(),
            Some(value) => budget(value).ok_or_else(|| format!("the budget `{value}`"))?,
        },
        turn: match step.get("turn") {
            None => None,
            Some(Value::String(turn)) if turn == "none" => Some(Said::None),
            Some(Value::String(turn)) => Some(Said::Turn(Name(turn.clone()))),
            Some(turn) => return Err(format!("the turn `{turn}`")),
        },
        parent: step.get("parent").map(id).transpose()?,
        about: step.get("about").map(id).transpose()?,
        reply_by: match step.get("reply_by") {
            None => None,
            Some(value) => Some(Time(
                value
                    .as_u64()
                    .ok_or_else(|| format!("the time to reply by `{value}`"))?,
            )),
        },
        copies: match step.get("copies") {
            None => 1,
            Some(value) => value
                .as_u64()
                .and_then(|copies| u32::try_from(copies).ok())
                .ok_or_else(|| format!("the copies `{value}`"))?,
        },
    }))
}

/// A send's budget: an object of each meter's name and the amount it gives, in its order.
fn budget(value: &Value) -> Option<Vec<(Meter, Amount)>> {
    value
        .as_object()?
        .iter()
        .map(|(named, amount)| Some((Meter(Name(named.clone())), Amount(amount.as_i64()?))))
        .collect()
}
