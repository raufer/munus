// SPDX-License-Identifier: Apache-2.0
//! The bytes the store keeps of an entry and of a fact: each in a form of the machine's own,
//! numbered ([`FORM`]), read back into the kernel's own value whole. The form names every field
//! of the kernel's type it holds, with no field left to a default, so that a field the kernel
//! gains stops the build of this module until the form says what becomes of it.
//!
//! A fact of four kinds is kept: a role, a hold, a message and a task, the kinds the plane's
//! first path makes. A gated act, an offer and a set are refused, by their kind, and whoever
//! spells one stops there as not built. A role has no id of its own and is kept under a key made
//! from its name, [`role`], which holds a space and so is no id the plane makes, which never does.
//!
//! The form is the machine's and is published nowhere: what a surface serves is the wire's, and
//! the wire's entry, which names no owner as an author and no chain of holds, is a published
//! edge that this form does not round-trip through.

mod form;

use kernel::saying::task;
use kernel::shape::ledger::{Entry, Fact, Id, Name};
use kernel::shape::seats::Hold;
use serde_json::{Map, Value};
use store::Keys;

pub use form::Unread;

use form::Form;

/// The number of the form this module writes and the only one it reads.
pub const FORM: u64 = 1;

/// Says that a fact is of a kind the machine does not keep yet, and which.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotKept(pub &'static str);

/// Returns the bytes kept of `entry`, in the form [`FORM`].
#[must_use]
pub fn entry(entry: &Entry) -> Vec<u8> {
    written("entry", entry.put())
}

/// Reads an entry back from the bytes [`entry`] wrote.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no entry in the form [`FORM`].
pub fn read_entry(bytes: &[u8]) -> Result<Entry, Unread> {
    let object = object(bytes)?;
    let entry = object
        .get("entry")
        .ok_or_else(|| Unread("bytes that hold no entry".to_owned()))?;
    Form::get(entry)
}

/// Returns the fact the store keeps of `fact`: the id it is kept under, the bytes kept of it in
/// the form [`FORM`], and `keys`, the keys the kernel gives it, which the machine passes and never
/// makes.
///
/// # Errors
///
/// A [`NotKept`] naming the kind of a gated act, an offer or a set.
pub fn fact(fact: &Fact, keys: Keys) -> Result<store::Fact, NotKept> {
    let (id, kind, value) = match fact {
        Fact::Role(role) => (self::role(&role.name), "role", role.put()),
        Fact::Hold(hold) => (held(hold).clone(), "hold", hold.put()),
        Fact::Message(message) => (message.id.clone(), "message", message.put()),
        Fact::Task(task) => (task::id(task).clone(), "task", task.put()),
        Fact::Gated(_) => return Err(NotKept("a gated act")),
        Fact::Offer(_) => return Err(NotKept("an offer")),
        Fact::Set(_) => return Err(NotKept("a set")),
    };
    Ok(store::Fact {
        id,
        written: written(kind, value),
        keys,
    })
}

/// Reads a fact back from the bytes [`fact`] wrote.
///
/// # Errors
///
/// An [`Unread`] where the bytes are no fact of a kept kind in the form [`FORM`].
pub fn read_fact(bytes: &[u8]) -> Result<Fact, Unread> {
    let object = object(bytes)?;
    if let Some(role) = object.get("role") {
        return Form::get(role).map(Fact::Role);
    }
    if let Some(hold) = object.get("hold") {
        return Form::get(hold).map(Fact::Hold);
    }
    if let Some(message) = object.get("message") {
        return Form::get(message).map(Fact::Message);
    }
    if let Some(task) = object.get("task") {
        return Form::get(task).map(Fact::Task);
    }
    Err(Unread("a fact of no kind the machine keeps".to_owned()))
}

/// Returns the key a role named `name` is kept under: its name after `role `, which holds a space
/// and so is no id the plane makes.
#[must_use]
pub fn role(name: &Name) -> Id {
    Id(format!("role {}", name.0))
}

/// A hold's id.
const fn held(hold: &Hold) -> &Id {
    match hold {
        Hold::Live(live) => &live.id,
        Hold::Ended(ended) => &ended.id,
    }
}

/// The bytes of `value` under `kind`, with the form's number.
fn written(kind: &str, value: Value) -> Vec<u8> {
    let mut object = Map::new();
    object.insert("form".to_owned(), Value::from(FORM));
    object.insert(kind.to_owned(), value);
    Value::Object(object).to_string().into_bytes()
}

/// The object `bytes` hold, once its form's number is [`FORM`] and it holds one value beside it.
fn object(bytes: &[u8]) -> Result<Map<String, Value>, Unread> {
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|error| Unread(format!("bytes that are no JSON: {error}")))?;
    let Value::Object(object) = value else {
        return Err(Unread("bytes that hold no object".to_owned()));
    };
    match object.get("form").and_then(Value::as_u64) {
        Some(FORM) if object.len() == 2 => Ok(object),
        Some(FORM) => Err(Unread("a form that holds other than one value".to_owned())),
        Some(other) => Err(Unread(format!("the form {other}, where {FORM} is read"))),
        None => Err(Unread("bytes that name no form".to_owned())),
    }
}
