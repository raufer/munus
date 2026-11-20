// SPDX-License-Identifier: Apache-2.0
//! Whether a client written against one schema can read what a later schema describes (OUT-003).
//!
//! The rules of a schema, from the older to the newer, field by field:
//!
//! - every field stays, and keeps a compatible schema;
//! - the set of required fields stays the same: a field that was optional
//!   stays optional, one that was required stays required, and a field that is
//!   added is optional, so that an older client may ignore it;
//! - a sum's members all stay, each compared with itself by its name; a member
//!   may be added only where the sum is open on the wire, that is, where it
//!   sits beside a member for the unknown (`anyOf` of the sum and a catch-all,
//!   a string or an object of one key), and only with a name that the older
//!   catch-all reads. Each clause that pairs a known member with what it
//!   carries is a member too, and one may be added with its member;
//! - every other keyword that constrains a value, a field's type among them
//!   and a constraint beside a `$ref`, stays exactly as it was.
//!
//! The rules fail safe: they refuse some narrowings that an older client
//! could read, since they cannot tell those apart from a break. What only
//! annotates (a description, a title, the draft) may change. The example
//! `schemas` includes this file too, and refuses to write a schema that
//! breaks the one committed.

use std::collections::BTreeSet;

use serde_json::{Map, Value};

/// The keywords that annotate a schema and constrain no value.
const ANNOTATIONS: [&str; 5] = ["description", "title", "$schema", "$comment", "$defs"];

/// Returns each way in which `new` breaks a client written against `old`, one
/// sentence each; nothing when such a client can read every value that `new`
/// describes.
pub fn breaks(old: &Value, new: &Value) -> Vec<String> {
    let mut walk = Walk {
        old_root: old,
        new_root: new,
        seen: BTreeSet::new(),
        found: Vec::new(),
    };
    walk.compare(old, new, "the shape", Sum::Closed);
    walk.found
}

/// Whether a sum met on the way may gain members, and, where it is open on
/// the wire, the older member for the unknown that a new member's name must
/// satisfy.
#[derive(Clone, Copy)]
enum Sum<'a> {
    /// The sum sits beside a member for the unknown, or is a list of clauses
    /// that pair members, which has none.
    Open(Option<&'a Value>),
    /// The sum is closed on the wire.
    Closed,
}

/// One comparison of two schemas, with the pairs of definitions already
/// compared, each with whether the sum was open there.
struct Walk<'a> {
    old_root: &'a Value,
    new_root: &'a Value,
    seen: BTreeSet<(String, String, bool)>,
    found: Vec<String>,
}

impl<'a> Walk<'a> {
    fn compare(&mut self, old: &'a Value, new: &'a Value, at: &str, sum: Sum<'a>) {
        self.compare_beside_references(old, new, at);
        let open = matches!(sum, Sum::Open(_));
        if let (Some(old_ref), Some(new_ref)) = (reference(old), reference(new))
            && !self
                .seen
                .insert((old_ref.to_owned(), new_ref.to_owned(), open))
        {
            return;
        }
        let (Some(old), Some(new)) = (target(self.old_root, old), target(self.new_root, new))
        else {
            self.found
                .push(format!("{at}: a reference names no definition."));
            return;
        };
        if let (Value::Object(old), Value::Object(new)) = (old, new) {
            self.compare_objects(old, new, at, sum);
        } else if old != new {
            self.found
                .push(format!("{at}: the schema changed from `{old}` to `{new}`."));
        }
    }

    /// Compares what is written beside a `$ref`, which the definition it
    /// names does not hold.
    fn compare_beside_references(&mut self, old: &Value, new: &Value, at: &str) {
        let beside = |schema: &Value| -> Option<Value> {
            let object = schema.as_object()?;
            object.get("$ref")?;
            let mut rest = stripped(schema);
            rest.as_object_mut()?.remove("$ref");
            Some(rest)
        };
        let empty = Value::Object(Map::new());
        match (beside(old), beside(new)) {
            (Some(old_rest), Some(new_rest)) if old_rest != new_rest => {
                self.changed(at, "beside `$ref`", Some(&old_rest), Some(&new_rest));
            }
            (Some(rest), None) | (None, Some(rest)) if rest != empty => {
                self.changed(at, "beside `$ref`", Some(&rest), None);
            }
            _ => {}
        }
    }

    fn compare_objects(
        &mut self,
        old: &'a Map<String, Value>,
        new: &'a Map<String, Value>,
        at: &str,
        sum: Sum<'a>,
    ) {
        if let Some((member, unknown)) = open_member(old) {
            match open_member(new) {
                Some((new_member, new_unknown)) => {
                    self.compare(member, new_member, at, Sum::Open(Some(unknown)));
                    if without_exclusions(unknown) != without_exclusions(new_unknown) {
                        self.changed(at, "the unknown member", Some(unknown), Some(new_unknown));
                    }
                    let kept = exclusions(new_unknown);
                    for name in exclusions(unknown).difference(&kept) {
                        self.found.push(format!(
                            "{at}: the member for the unknown no longer excludes `{name}`, so it reads that member's key with any value."
                        ));
                    }
                }
                None => self
                    .found
                    .push(format!("{at}: the sum is no longer open on the wire.")),
            }
            return;
        }
        let keys: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
        for key in keys {
            match key.as_str() {
                "$ref" => {}
                "properties" => self.compare_fields(old, new, at),
                "required" => self.compare_required(old, new, at),
                "items" => match (old.get(key), new.get(key)) {
                    (Some(old_items), Some(new_items)) => {
                        self.compare(old_items, new_items, &format!("{at}[]"), Sum::Closed);
                    }
                    (old_items, new_items) => self.changed(at, key, old_items, new_items),
                },
                "oneOf" | "anyOf" => self.compare_branches(old, new, key, at, sum),
                "allOf" => self.compare_branches(old, new, key, at, Sum::Open(None)),
                annotation if ANNOTATIONS.contains(&annotation) => {}
                _ => {
                    let (old_value, new_value) = (old.get(key), new.get(key));
                    if old_value.map(stripped) != new_value.map(stripped) {
                        self.changed(at, key, old_value, new_value);
                    }
                }
            }
        }
    }

    fn compare_fields(
        &mut self,
        old: &'a Map<String, Value>,
        new: &'a Map<String, Value>,
        at: &str,
    ) {
        let Some(old_fields) = old.get("properties").and_then(Value::as_object) else {
            return;
        };
        let new_fields = new.get("properties").and_then(Value::as_object);
        for (name, old_field) in old_fields {
            match new_fields.and_then(|fields| fields.get(name)) {
                Some(new_field) => {
                    self.compare(old_field, new_field, &format!("{at}.{name}"), Sum::Closed);
                }
                None => self
                    .found
                    .push(format!("{at}: the field `{name}` is removed.")),
            }
        }
    }

    fn compare_required(&mut self, old: &Map<String, Value>, new: &Map<String, Value>, at: &str) {
        let (old_required, new_required) = (names(old.get("required")), names(new.get("required")));
        for name in old_required.difference(&new_required) {
            self.found.push(format!(
                "{at}: the field `{name}` was required and is no longer, so an older client may miss it."
            ));
        }
        for name in new_required.difference(&old_required) {
            self.found.push(format!(
                "{at}: the field `{name}` is made required, so a value that an older client holds without it is refused."
            ));
        }
    }

    fn compare_branches(
        &mut self,
        old: &'a Map<String, Value>,
        new: &'a Map<String, Value>,
        key: &str,
        at: &str,
        sum: Sum<'a>,
    ) {
        let (Some(old_branches), Some(new_branches)) = (
            old.get(key).and_then(Value::as_array),
            new.get(key).and_then(Value::as_array),
        ) else {
            self.changed(at, key, old.get(key), new.get(key));
            return;
        };
        if let (Some(old_members), Some(new_members)) =
            (members(old_branches), members(new_branches))
        {
            self.compare_members(&old_members, &new_members, at, sum);
            return;
        }
        if old_branches.len() != new_branches.len() {
            self.changed(at, key, old.get(key), new.get(key));
            return;
        }
        for (index, (old_branch, new_branch)) in old_branches.iter().zip(new_branches).enumerate() {
            self.compare(
                old_branch,
                new_branch,
                &format!("{at}#{index}"),
                Sum::Closed,
            );
        }
    }

    /// Compares the members of two sums by their names.
    fn compare_members(&mut self, old: &[Member<'a>], new: &[Member<'a>], at: &str, sum: Sum<'a>) {
        for member in old {
            match new.iter().find(|now| now.shown == member.shown) {
                Some(now) => {
                    self.compare(
                        member.branch,
                        now.branch,
                        &format!("{at}#{}", member.shown),
                        Sum::Closed,
                    );
                }
                None => self.found.push(format!(
                    "{at}: the member {} is taken out of the sum.",
                    member.shown
                )),
            }
        }
        for added in new
            .iter()
            .filter(|now| !old.iter().any(|member| member.shown == now.shown))
        {
            match sum {
                Sum::Closed => self.found.push(format!(
                    "{at}: the member {} is added to a sum that is closed on the wire, which an older client refuses.",
                    added.shown
                )),
                Sum::Open(Some(unknown)) if !admits(unknown, &added.name) => self.found.push(format!(
                    "{at}: the member {} is added to an open sum, and an older reader's member for the unknown refuses its spelling.",
                    added.shown
                )),
                Sum::Open(_) => {}
            }
        }
    }

    fn changed(&mut self, at: &str, key: &str, old: Option<&Value>, new: Option<&Value>) {
        let shown = |value: Option<&Value>| {
            value.map_or_else(
                || "nothing".to_owned(),
                |value| format!("`{}`", stripped(value)),
            )
        };
        self.found.push(format!(
            "{at}: `{key}` changed from {} to {}.",
            shown(old),
            shown(new)
        ));
    }
}

/// A branch of a sum, by its member's name: as the messages show it, and as the wire spells it.
struct Member<'a> {
    shown: String,
    name: String,
    branch: &'a Value,
}

/// Whether the member for the unknown `unknown` reads a member named `name`.
/// A pattern that this test does not know is taken to refuse it, so that an
/// addition it cannot judge is a break.
fn admits(unknown: &Value, name: &str) -> bool {
    let pattern = unknown.get("pattern").or_else(|| {
        unknown
            .get("propertyNames")
            .and_then(|names| names.get("pattern"))
    });
    match pattern.and_then(Value::as_str) {
        None => true,
        Some(pattern) if pattern == munus_wire::Name::PATTERN => {
            munus_wire::Name::new(name).is_ok()
        }
        Some(_) => false,
    }
}

/// Returns the reference that a schema is, if it is one.
fn reference(schema: &Value) -> Option<&str> {
    schema.get("$ref").and_then(Value::as_str)
}

/// Returns the definition that `schema` refers to in `root`, or `schema` itself when it is no reference.
fn target<'a>(root: &'a Value, schema: &'a Value) -> Option<&'a Value> {
    match reference(schema) {
        Some(pointer) => root.pointer(pointer.strip_prefix('#')?),
        None => Some(schema),
    }
}

/// Returns the sum and the member for the unknown, where `schema` is an open
/// sum: `anyOf` of the sum and a catch-all, a string or an object.
fn open_member(schema: &Map<String, Value>) -> Option<(&Value, &Value)> {
    let branches = schema.get("anyOf")?.as_array()?;
    let [member, unknown] = branches.as_slice() else {
        return None;
    };
    let catch_all = unknown.get("$ref").is_none()
        && unknown.get("oneOf").is_none()
        && matches!(
            unknown.get("type").and_then(Value::as_str),
            Some("string" | "object")
        );
    catch_all.then_some((member, unknown))
}

/// Returns the names of the known members that a catch-all excludes, which only grow.
fn exclusions(unknown: &Value) -> BTreeSet<String> {
    names(unknown.pointer("/propertyNames/not/enum"))
}

/// Returns a catch-all without the list of the known members it excludes,
/// which grows with the sum.
fn without_exclusions(unknown: &Value) -> Value {
    let mut unknown = stripped(unknown);
    if let Some(names) = unknown
        .get_mut("propertyNames")
        .and_then(Value::as_object_mut)
    {
        names.remove("not");
    }
    unknown
}

/// Returns each branch of a sum by its member's name, or `None` when a
/// branch names no member.
fn members(branches: &[Value]) -> Option<Vec<Member<'_>>> {
    branches
        .iter()
        .map(|branch| {
            member(branch).map(|(shown, name)| Member {
                shown,
                name,
                branch,
            })
        })
        .collect()
}

/// Returns the name of the member that `branch` is, if it is one, as the
/// messages show it and as the wire spells it. A branch names one by a
/// constant, by the one key of an object, or by the constant its `if` asks of
/// one field.
fn member(branch: &Value) -> Option<(String, String)> {
    let spelt = |value: &Value| {
        value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned)
    };
    if let Some(constant) = branch.get("const") {
        return Some((format!("`{constant}`"), spelt(constant)));
    }
    if let Some(Value::Array(required)) = branch.get("required")
        && let ([Value::String(key)], Some(fields)) = (
            required.as_slice(),
            branch.get("properties").and_then(Value::as_object),
        )
        && fields.len() == 1
    {
        return Some((format!("`{key}`"), key.clone()));
    }
    let condition: Vec<(&String, &Value)> = branch
        .get("if")?
        .get("properties")?
        .as_object()?
        .iter()
        .collect();
    let [(field, value)] = condition.as_slice() else {
        return None;
    };
    let constant = value.get("const")?;
    Some((format!("`{field}` `{constant}`"), spelt(constant)))
}

/// Returns the names in a list of names, such as a schema's `required`.
fn names(list: Option<&Value>) -> BTreeSet<String> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// Returns a schema with its annotations taken out at every depth, so that
/// two schemas that differ only in their words compare equal. The names of a
/// schema's fields are kept, whatever they are.
fn stripped(schema: &Value) -> Value {
    match schema {
        Value::Object(object) => Value::Object(
            object
                .iter()
                .filter(|(key, _)| !ANNOTATIONS.contains(&key.as_str()))
                .map(|(key, value)| {
                    let value = match (key.as_str(), value) {
                        ("properties", Value::Object(fields)) => Value::Object(
                            fields
                                .iter()
                                .map(|(name, field)| (name.clone(), stripped(field)))
                                .collect(),
                        ),
                        _ => stripped(value),
                    };
                    (key.clone(), value)
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(stripped).collect()),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => schema.clone(),
    }
}
