// SPDX-License-Identifier: Apache-2.0
//! The kernel's outputs in the kit's words: a verdict as a step's observation, and what a
//! reader sees as a read's answer. Only words are spelled here: every value is the kernel's.
//!
//! A task's read holds two fields whose state no input the kernel takes yet can move: the set it
//! is a copy in, and the hands at its doors. Each reads as it stands at a task's opening, which is
//! what the model gives, until the input that moves it is built and gives it state.

use kernel::ledger::budget;
use kernel::project::Seen;
use kernel::saying;
use kernel::saying::task::{self, Position};
use kernel::shape::act::Act;
use kernel::shape::ask::{Heard, Verdict};
use kernel::shape::envelope::{Kind, Said};
use kernel::shape::ledger::{Entry, Fact, Outcome};
use kernel::shape::machine::{Referred, Values};
use kernel::shape::parties::{Author, Capacity, Party};
use kernel::shape::seats::{Ending, Hold, Holder, Lapse, Region};
use kernel::shape::task::{By, Custodian, Ending as Ended, Reason, Task};
use kernel::shape::turn::Item;
use serde_json::{Map, Value, json};

use crate::driver::{Fault, Observation};
use crate::kernel::spell::text;

/// Returns the observation a verdict gives (§13): its outcome, its refusal, its receipt and the
/// entries it appends.
///
/// # Errors
///
/// A [`Fault`] for an entry whose effect names a fact the verdict does not carry.
pub fn observation(verdict: &Verdict) -> Result<Observation, Fault> {
    let (outcome, refusal) = match &verdict.act {
        Ok(entry) => (outcome(entry.outcome), None),
        Err(refusal) => {
            let mut said = Map::new();
            said.insert("code".to_owned(), json!(refusal.code.0));
            if let Some(rule) = &refusal.rule {
                said.insert("rule".to_owned(), json!(rule.0));
            }
            if let Some((key, value)) = values(&refusal.values) {
                said.insert(key.to_owned(), value);
            } else if refusal.code.0 == UNDECLARED {
                said.insert("nearest".to_owned(), json!([]));
            }
            ("refused", Some(Value::Object(said)))
        }
    };
    let receipt = verdict.receipt.as_ref().map(|receipt| {
        let mut said = Map::new();
        let refers = match &receipt.refers {
            Referred::One(id) => json!(id.0),
            Referred::Several(ids) => json!(ids.iter().map(|id| id.0.as_str()).collect::<Vec<_>>()),
        };
        said.insert("ref".to_owned(), refers);
        if let Some(outcome) = receipt.outcome {
            said.insert("outcome".to_owned(), json!(self::outcome(outcome)));
        }
        Value::Object(said)
    });
    let entries = verdict
        .entries()
        .map(|entry| self::entry(entry, &verdict.facts))
        .collect::<Result<Vec<_>, Fault>>()?;
    Ok(Observation {
        outcome: outcome.to_owned(),
        refusal,
        receipt,
        entries,
    })
}

/// Returns the observation a signal's outcome gives (§13): `ok`, or `refused` with its refusal,
/// and the entries that followed on its way.
///
/// # Errors
///
/// A [`Fault`] for an entry whose effect names a fact the outcome does not carry.
pub fn heard(heard: &Heard) -> Result<Observation, Fault> {
    let entries = heard
        .due
        .iter()
        .map(|entry| self::entry(entry, &heard.facts))
        .collect::<Result<Vec<_>, Fault>>()?;
    let refusal = heard.kept.as_ref().err().map(|refusal| {
        let mut said = Map::new();
        said.insert("code".to_owned(), json!(refusal.code.0));
        Value::Object(said)
    });
    Ok(Observation {
        outcome: if refusal.is_some() { "refused" } else { "ok" }.to_owned(),
        refusal,
        receipt: None,
        entries,
    })
}

/// An entry as the kit writes it (§1.1).
fn entry(entry: &Entry, facts: &[Fact]) -> Result<Value, Fault> {
    let effects = entry
        .effects
        .iter()
        .map(|effect| {
            let kind = facts
                .iter()
                .find_map(|fact| kind_of(fact, &effect.fact))
                .ok_or_else(|| Fault(format!("the verdict carries no fact `{}`", effect.fact.0)))?;
            Ok(json!({"kind": kind, "id": effect.fact.0}))
        })
        .collect::<Result<Vec<_>, Fault>>()?;
    let mut declared: Vec<Value> = entry.declared.said.iter().map(said).collect();
    let mut fields = entry.declared.fields.clone();
    fields.sort();
    declared.extend(
        fields
            .iter()
            .map(|(name, value)| json!([name.0, said(value)])),
    );
    if !entry.declared.budgets.is_empty() {
        return Err(Fault(
            "the kit's words for a budget declared are not spelled".to_owned(),
        ));
    }
    let mut said = json!({
        "generation": entry.generation.0,
        "revision": entry.revision.0,
        "time": entry.time.0,
        "author": author(&entry.author),
        "act": act(entry.act),
        "declared": declared,
        "outcome": outcome(entry.outcome),
        "effects": effects,
    });
    // A reaction's entry also says when it was due, and the id the plane derived for it.
    if let (Outcome::Applied { due }, Value::Object(fields)) = (entry.outcome, &mut said) {
        fields.insert("due".to_owned(), json!(due.0));
        fields.insert("id".to_owned(), json!(entry.id.0));
    }
    Ok(said)
}

/// One thing an act stated, as `declared` writes it (§1.1).
fn said(said: &Said) -> Value {
    match said {
        Said::Name(name) => json!(name.0),
        Said::Seat(seat) => json!(text(seat)),
        Said::Number(number) => json!(number),
        Said::Waits(waits) => gated::waits(waits),
    }
}

/// The code of a name that is not declared, whose refusal states its nearest valid names even
/// where none is near, as the kit writes it (§8.1); a capacity not held states none then.
const UNDECLARED: &str = "undeclared";

/// The values a refusal carries, by the kit's key for their kind; none where it carries none, or
/// no nearest name (§8.1, §13).
fn values(values: &Values) -> Option<(&'static str, Value)> {
    match values {
        Values::None => None,
        Values::Nearest(names) if names.is_empty() => None,
        Values::Nearest(names) => {
            Some(("nearest", names.iter().map(|name| json!(name.0)).collect()))
        }
        Values::Recorded(id) => Some(("recorded", json!(id.0))),
        Values::Left(left) => Some(("left", json!(left.0))),
        Values::Holders(holders) => Some(("holders", holders.iter().map(holder).collect())),
    }
}

/// The kind of `fact`, as an effect names it, where its id is `id`.
fn kind_of(fact: &Fact, id: &kernel::shape::ledger::Id) -> Option<&'static str> {
    match fact {
        Fact::Hold(Hold::Live(live)) if live.id == *id => Some("hold"),
        Fact::Hold(Hold::Ended(ended)) if ended.id == *id => Some("hold"),
        Fact::Message(message) if message.id == *id => Some("message"),
        Fact::Task(found) if task::id(found) == id => Some("task"),
        Fact::Gated(found) if kernel::time::gated::id(found) == id => Some("gated act"),
        Fact::Hold(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Role(_)
        | Fact::Gated(_)
        | Fact::Offer(_) => None,
    }
}

/// An entry's author: `plane`, or the principal, the seat and the capacity.
fn author(author: &Author) -> Value {
    match author {
        Author::Plane(_) => json!("plane"),
        Author::Owner(principal) => {
            json!({"principal": principal.0.0, "seat": null, "capacity": null})
        }
        Author::Principal {
            principal,
            seat,
            capacity,
            chain: _,
        } => json!({
            "principal": principal.0.0,
            "seat": text(seat),
            "capacity": capacity.as_ref().map(|capacity| match capacity {
                Capacity::Seat(seat) => text(seat),
                Capacity::Hold(id) | Capacity::Grant(id) => id.0.clone(),
            }),
        }),
    }
}

/// An outcome's word (§1.1).
const fn outcome(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Admitted => "admitted",
        Outcome::Gated => "gated",
        Outcome::Applied { .. } => "applied",
    }
}

/// An act's word of §7's closed set, or a reaction's of §8.2's closed sum.
const fn act(act: Act) -> &'static str {
    match act {
        Act::Take => "take",
        Act::Hand => "transfer",
        Act::Send => "send",
        Act::Ask => "ask",
        Act::Promise => "promise",
        Act::Assign => "assign",
        Act::Amend => "amend",
        Act::Release => "release",
        Act::Refuse => "refuse",
        Act::Answer => "answer",
        Act::Report => "report",
        Act::Attend => "attend",
        Act::Cancel => "cancel",
        Act::Revoke => "revoke",
        Act::Post => "post",
        Act::Witness => "witness",
        Act::Apply => "apply",
        Act::Watch => "watch",
        Act::Rule => "rule",
        Act::Grant => "grant",
        Act::Open => "open",
        Act::Redact => "redact",
        Act::Reaction(reaction) => reaction.word(),
    }
}

/// Returns what a reader sees, as the kit's answer to its read (§13): `null` for nothing.
///
/// # Errors
///
/// A [`Fault`] for a value the kit has no word for.
pub fn seen(seen: &Seen) -> Result<Value, Fault> {
    Ok(match seen {
        Seen::Nothing => Value::Null,
        Seen::Hold { hold, tokens } => hold_read(hold, tokens)?,
        Seen::Seat {
            unattended,
            gated,
            vacant,
        } => json!({"unattended": unattended, "gated": gated, "vacant": vacant}),
        Seen::Head(served) => Value::Array(
            served
                .iter()
                .map(|served| json!({"word": item(served.word), "fact": served.fact.0}))
                .collect(),
        ),
        Seen::Task {
            task,
            position,
            unattended,
            showings,
        } => task_read(task, (*position, *unattended, *showings)),
        Seen::Gated(found) => gated::read(found),
        Seen::Turn { turn, open } => json!({
            "open": open,
            "fetched": saying::turn::fetched(turn)
                .iter()
                .map(|fetched| fetched.task.0.clone())
                .collect::<Vec<_>>(),
        }),
        Seen::Budget(carried) => json!({
            "amount": carried.budget.amount.0,
            "drawn_on": carried.budget.drawn_on.as_ref().map(|task| task.0.clone()),
            "allotted": carried.allotted.0,
            "used": carried.used.0,
            "left": budget::left(carried).0,
            "overrun": carried.overrun,
        }),
        Seen::Message(message) => {
            let author = match &message.envelope.source.author {
                Author::Principal { seat, .. } => json!(text(seat)),
                Author::Owner(_) | Author::Plane(_) => Value::Null,
            };
            let kind = match &message.envelope.kind {
                Kind::Message(Some(name)) => json!(name.0),
                Kind::Message(None) => Value::Null,
                Kind::Scope
                | Kind::Seat
                | Kind::Registration
                | Kind::Binding
                | Kind::Grant
                | Kind::Selection
                | Kind::Subscription
                | Kind::Task(_)
                | Kind::Report(_)
                | Kind::Record(_)
                | Kind::Clause
                | Kind::DeclaredName
                | Kind::Protocol => return Err(Fault("a message of no message's kind".to_owned())),
            };
            json!({
                "author": author,
                "to": party(&message.to)?,
                "about": message.envelope.about.as_ref().map(|about| about.fact.0.clone()),
                "kind": kind,
                "audience": null,
            })
        }
    })
}

/// A party as the kit writes it.
fn party(party: &Party) -> Result<Value, Fault> {
    match party {
        Party::Seat(seat) => Ok(json!(text(seat))),
        Party::Selection(selection) => Ok(Value::Array(
            selection
                .seats
                .iter()
                .map(|seat| json!(text(seat)))
                .collect(),
        )),
        Party::Scope(_) | Party::Plane(_) => Err(Fault("a party the kit writes no way".to_owned())),
    }
}

/// A head's word (§4.6).
const fn item(item: Item) -> &'static str {
    match item {
        Item::Task => "task",
        Item::Joined => "joined",
        Item::Ending => "ending",
        Item::Crossing => "crossing",
        Item::Aside => "aside",
        Item::Unreached => "unreached",
        Item::Ask => "ask",
        Item::JudgedGate => "judged-gate",
        Item::Unanswered => "unanswered",
        Item::RecordBelowFloor => "record-below-floor",
        Item::Notice => "notice",
    }
}

/// A hold's read (§13).
fn hold_read(
    hold: &Hold,
    tokens: &[(
        kernel::shape::parties::Principal,
        kernel::shape::seats::Token,
    )],
) -> Result<Value, Fault> {
    let (holder, region, generation, units) = match hold {
        Hold::Live(live) => (&live.holder, &live.region, live.generation, live.units),
        Hold::Ended(ended) => (&ended.holder, &ended.region, ended.generation, ended.units),
    };
    let seat = match region {
        Region::Seat(seat) => text(seat),
        Region::Prefix {
            space: _,
            role,
            prefix,
        } => format!("{}/{}", role.0, prefix.0),
        Region::Interval { .. } | Region::All { .. } => {
            return Err(Fault(
                "the kit's words for a hold of an interval or of every seat are not spelled"
                    .to_owned(),
            ));
        }
    };
    let holder = self::holder(holder);
    let (live, ended, ended_at) = match hold {
        Hold::Live(_) => (true, Value::Null, Value::Null),
        Hold::Ended(ended) => (false, json!(ending(&ended.ending)?), json!(ended.ended.0)),
    };
    let mut read = json!({
        "seat": seat, "holder": holder, "live": live, "ended": ended,
        "ended_at": ended_at, "generation": generation.0, "units": units,
    });
    if live && let Value::Object(fields) = &mut read {
        let token: Map<String, Value> = tokens
            .iter()
            .map(|(principal, token)| {
                let value = token.revision.map_or_else(
                    || json!({"generation": token.generation.0, "orders": false}),
                    |revision| json!({"generation": token.generation.0, "revision": revision.0}),
                );
                (principal.0.0.clone(), value)
            })
            .collect();
        fields.insert("token".to_owned(), Value::Object(token));
    }
    Ok(read)
}

/// Who holds, as the kit writes it: a principal by its name, a seat as `<role>/<point>`.
fn holder(holder: &Holder) -> Value {
    match holder {
        Holder::Principal(principal) => json!(principal.0.0),
        Holder::Seat(seat) => json!(text(seat)),
    }
}

/// How a hold ended, as the kit writes it.
fn ending(ending: &Ending) -> Result<&'static str, Fault> {
    match ending {
        Ending::Release => Ok("released"),
        Ending::Lapse(Lapse::Lease) => Ok("lapsed"),
        Ending::Lapse(Lapse::Term) => Ok("expired"),
        Ending::Lapse(Lapse::Revoke) => Ok("revoked"),
        Ending::Lapse(Lapse::Restore) => Ok("generation"),
        Ending::Lapse(Lapse::Source) | Ending::Hand(_) => Err(Fault(
            "the kit's word for this ending of a hold is not spelled".to_owned(),
        )),
    }
}

/// A task's read (§13), from the task, its position and whether it is unattended.
fn task_read(found: &Task, (position, unattended, showings): (Position, bool, u32)) -> Value {
    let envelope = task::envelope(found);
    let (to, custodian, ended) = match found {
        Task::Gated(gated) => (&gated.to, None, None),
        Task::Waiting(waiting) => (&waiting.to, None, None),
        Task::Taken(taken) => (&taken.to, Some(&taken.custody.custodian), None),
        Task::Working(working) => (&working.to, Some(&working.custody.custodian), None),
        Task::Closed(closed) => (&closed.to, None, Some(closed.ending)),
    };
    let custodian = match custodian {
        Some(Custodian::Runtime(runtime)) => json!(runtime.principal.0.0),
        Some(Custodian::Seat { seat: _, principal }) => json!(principal.0.0),
        None => Value::Null,
    };
    let history = task::history(found);
    let (ending, detail) = match ended {
        None => (Value::Null, Value::Null),
        Some(Ended::Completed(by)) => (
            json!("completed"),
            json!(match by {
                By::Attention => "attention",
                By::Answer => "answer",
                By::Report => "report",
            }),
        ),
        Some(Ended::Refused(reason)) => (
            json!("refused"),
            json!(match reason {
                Reason::Declined => "declined",
                Reason::Failed => "failed",
                Reason::Gone => "gone",
            }),
        ),
        Some(Ended::Canceled) => (json!("canceled"), Value::Null),
        Some(Ended::Expired) => (json!("expired"), Value::Null),
    };
    json!({
        "to": text(to),
        "position": match position {
            Position::Gated => "gated",
            Position::Waiting => "waiting",
            Position::Taken => "taken",
            Position::Working => "working",
            Position::InputRequired => "input-required",
            Position::SetAside => "set aside",
            Position::Closed => "closed",
        },
        "generation": envelope.lifetime.generation.0,
        "custodian": custodian,
        "ending": ending,
        "detail": detail,
        "deadline": task::deadline(envelope).map(|time| time.0),
        "parent": envelope.source.parent.as_ref().map(|parent| parent.0.clone()),
        "set": null,
        "unattended": unattended,
        "input_required": position == Position::InputRequired,
        "set_aside": position == Position::SetAside,
        "showings": showings,
        "releases": history.releases,
        "redrives": history.redrives,
        "joined": history.joined.len(),
        "hands": {},
        "turn": history.turn.as_ref().map(|turn| turn.0.clone()),
        "offer": history.offer.map(|offer| offer.0),
    })
}

mod gated;
#[cfg(test)]
mod tests;
