// SPDX-License-Identifier: Apache-2.0
//! The kit's inputs in the kernel's words: an act of a step as the kernel's [`Made`], and a
//! seat both ways. An input, or a field of one, that the kernel's types cannot hold is not
//! built, in the step's own words.
//!
//! The capacity a step names by `capacity` is a hold, by its id (§2; §8.1, step 5).
//!
//! An act's id is its step's `id`, or, where the step states none, one the driver makes as a
//! client would before it sends, never made twice (§9, clause 3). Its digest is the text of
//! what the act states, every field but who made it and its id, with the keys in order: the
//! kernel compares digests and never makes one, and the kit compares none.

use kernel::acts::rule::Rule;
use kernel::acts::{Made, Releasing, Revoking, Stated, Taking};
use kernel::saying::send::Send;
use kernel::seats::declare::Declaration;
use kernel::seats::end::{Release, Revoke};
use kernel::seats::take::Take;
use kernel::shape::ledger::{Amount, Digest, Generation, Id, Meter, Name, Space, Time};
use kernel::shape::parties::{Capacity, Credential, Principal};
use kernel::shape::seats::{Breaks, Eligible, Lease, Match, Places, Seat};
use serde_json::{Map, Value};

use crate::driver::Built;
use crate::kernel::words;
use crate::names::canonical;

/// The fields of a step that say who made it and how it is named, which its digest leaves out.
const WHO: [&str; 5] = ["do", "act", "by", "as", "id"];

/// Returns a seat as the kit writes it, `<role>/<point>`.
#[must_use]
pub fn text(seat: &Seat) -> String {
    format!("{}/{}", seat.role.0, seat.point.0)
}

/// Returns the seat the kit writes as `<role>/<point>`, in `space`; none for any other value.
#[must_use]
pub fn seat(value: &Value, space: &Space) -> Option<Seat> {
    let (role, point) = value.as_str()?.split_once('/')?;
    Some(Seat {
        space: space.clone(),
        role: Name(role.to_owned()),
        point: Name(point.to_owned()),
    })
}

/// Returns the act of `step` as the kernel takes it, made in `space`, under the id `made`
/// where the step states none; not built for an input the kernel's types cannot hold.
#[must_use]
pub fn made(step: &Map<String, Value>, space: &Space, made: &str) -> Built<Made> {
    let not_built = |what: &str| Built::NotBuilt(format!("{}: {what}", words(step)));
    if step.get("do").and_then(Value::as_str) != Some("act") {
        return Built::NotBuilt(words(step));
    }
    let seat_as = match step.get("as") {
        None | Some(Value::Null) => None,
        Some(value) => match seat(value, space) {
            Some(seat) => Some(seat),
            None => return not_built("a seat made as that is no `<role>/<point>`"),
        },
    };
    let stated = match step.get("act").and_then(Value::as_str) {
        Some("rule") => rule(step),
        Some("take") => take(step, space),
        Some("send") => send(step, space),
        Some("release") if step.contains_key("hold") => release(step),
        Some("revoke") if step.contains_key("hold") => revoke(step),
        Some(_) | None => return Built::NotBuilt(words(step)),
    };
    let stated = match stated {
        Ok(stated) => stated,
        Err(what) => return not_built(&what),
    };
    let capacity = match step.get("capacity") {
        None => None,
        Some(Value::String(hold)) => Some(Capacity::Hold(Id(hold.clone()))),
        Some(value) => return not_built(&format!("the capacity `{value}`")),
    };
    let id = step
        .get("id")
        .and_then(Value::as_str)
        .map_or_else(|| made.to_owned(), str::to_owned);
    let said: Map<String, Value> = step
        .iter()
        .filter(|(key, _)| !WHO.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let by = step.get("by").and_then(Value::as_str).unwrap_or_default();
    Built::Answered(Made {
        credential: Credential(by.to_owned()),
        space: space.clone(),
        seat: seat_as,
        capacity,
        id: Id(id),
        digest: Digest(canonical(&Value::Object(said))),
        stated,
    })
}

/// Returns the fields of `step` beyond `allowed`, as the words of what is not built.
fn beyond(step: &Map<String, Value>, allowed: &[&str]) -> Result<(), String> {
    match step
        .keys()
        .find(|key| !WHO.contains(&key.as_str()) && !allowed.contains(&key.as_str()))
    {
        Some(key) => Err(format!("the field `{key}`")),
        None => Ok(()),
    }
}

/// A `rule` that declares a role.
fn rule(step: &Map<String, Value>) -> Result<Stated, String> {
    beyond(step, &["declares", "name", "declaration"])?;
    if !matches!(
        step.get("declares").and_then(Value::as_str),
        Some("role" | "role amendment")
    ) {
        return Err("a rule that declares no role".to_owned());
    }
    let name = step
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| "a role with no name".to_owned())?;
    let fields = step
        .get("declaration")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    Ok(Stated::Rule(Rule::Role {
        name: Name(name.to_owned()),
        declaration: declaration(&fields)?,
    }))
}

/// A role's declaration, from the fields the kit gives it.
fn declaration(fields: &Map<String, Value>) -> Result<Declaration, String> {
    let mut declaration = Declaration::default();
    let by_presence = fields.get("by_presence").and_then(Value::as_bool) == Some(true);
    for (field, value) in fields {
        let unread = || format!("the role's field `{field}` as `{value}`");
        match field.as_str() {
            "scope" => declaration.keys = value.as_str() == Some("key"),
            "eligible" => {
                declaration.eligible = Some(match value {
                    Value::String(word) if word == "any" => Eligible::Any,
                    Value::String(word) if word == "registrant" => Eligible::Declarer,
                    Value::Array(names) => Eligible::Principals(
                        names
                            .iter()
                            .map(|name| name.as_str().map(|name| Principal(Name(name.to_owned()))))
                            .collect::<Option<Vec<_>>>()
                            .ok_or_else(unread)?,
                    ),
                    Value::Null
                    | Value::Bool(_)
                    | Value::Number(_)
                    | Value::String(_)
                    | Value::Object(_) => {
                        return Err(unread());
                    }
                });
            }
            "places" => declaration.places = Some(places(value).ok_or_else(unread)?),
            "carries" => {
                declaration.carries = value
                    .as_array()
                    .and_then(|names| {
                        names
                            .iter()
                            .map(|name| name.as_str().map(|name| Name(name.to_owned())))
                            .collect()
                    })
                    .ok_or_else(unread)?;
            }
            "lease" | "term" if value.is_null() => {}
            "lease" => {
                declaration.lease = Some(Lease {
                    silence: Time(value.as_u64().ok_or_else(unread)?),
                    breaks: if by_presence {
                        Breaks::Presence
                    } else {
                        Breaks::Work
                    },
                });
            }
            "by_presence" => {}
            "keepalive" => declaration.keepalive = Some(value.as_bool().ok_or_else(unread)?),
            "match" => {
                declaration.matching = Some(match value.as_str() {
                    Some("exact") => Match::Exact,
                    Some("prefix") => Match::Prefix,
                    Some("interval") => Match::Interval,
                    Some(_) | None => return Err(unread()),
                });
            }
            "term" => declaration.term = Some(Time(value.as_u64().ok_or_else(unread)?)),
            "delay" => declaration.delay = Some(Time(value.as_u64().ok_or_else(unread)?)),
            _ => return Err(format!("the role's field `{field}`")),
        }
    }
    if by_presence && declaration.lease.is_none() {
        declaration.lease = Some(Lease {
            silence: Time(0),
            breaks: Breaks::Presence,
        });
    }
    Ok(declaration)
}

/// `places`: a number n is the range from 1 to n, a pair a range, `any` from 0 with no upper
/// end (§3.1).
fn places(value: &Value) -> Option<Places> {
    let number = |value: &Value| value.as_u64().and_then(|number| u32::try_from(number).ok());
    match value {
        Value::String(word) if word == "any" => Some(Places {
            lower: 0,
            upper: None,
        }),
        Value::Number(_) => Some(Places {
            lower: 1,
            upper: Some(number(value)?),
        }),
        Value::Array(range) => match range.as_slice() {
            [lower, upper] => Some(Places {
                lower: number(lower)?,
                upper: Some(number(upper)?),
            }),
            _ => None,
        },
        Value::Null | Value::Bool(_) | Value::String(_) | Value::Object(_) => None,
    }
}

/// A `take` of a seat in its taker's own name.
fn take(step: &Map<String, Value>, space: &Space) -> Result<Stated, String> {
    beyond(step, &["seat", "incarnation"])?;
    let seat = step
        .get("seat")
        .and_then(|value| seat(value, space))
        .ok_or_else(|| "a take of a seat that is no `<role>/<point>`".to_owned())?;
    let incarnation = match step.get("incarnation") {
        None | Some(Value::Null) => None,
        Some(value) => Some(Generation(
            value
                .as_u64()
                .ok_or_else(|| format!("the incarnation `{value}`"))?,
        )),
    };
    Ok(Stated::Take(Taking::Seat(Take { seat, incarnation })))
}

/// A `send` to one seat.
fn send(step: &Map<String, Value>, space: &Space) -> Result<Stated, String> {
    beyond(step, &["to", "content", "deadline", "capacity", "budget"])?;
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
        budget: match step.get("budget") {
            None => Vec::new(),
            Some(value) => budget(value).ok_or_else(|| format!("the budget `{value}`"))?,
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

/// A `release` of a hold, by its id.
fn release(step: &Map<String, Value>) -> Result<Stated, String> {
    beyond(step, &["hold"])?;
    let hold = step
        .get("hold")
        .and_then(Value::as_str)
        .ok_or_else(|| "a release of a hold that is no id".to_owned())?;
    Ok(Stated::Release(Releasing::Hold(Release {
        hold: Id(hold.to_owned()),
    })))
}

/// A `revoke` of a hold, by its id, with its ground.
fn revoke(step: &Map<String, Value>) -> Result<Stated, String> {
    beyond(step, &["hold", "ground"])?;
    let field = |key: &str| {
        step.get(key)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("a revoke of a hold with no `{key}`"))
    };
    Ok(Stated::Revoke(Revoking::Hold(Revoke {
        hold: Id(field("hold")?.to_owned()),
        ground: Name(field("ground")?.to_owned()),
    })))
}

#[cfg(test)]
mod tests;
