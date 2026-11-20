// SPDX-License-Identifier: Apache-2.0
//! The cases of the compatibility test: each change that an older client could not read must break, and each it can read must not.

use serde_json::{Map, Value, json};

use crate::compat::breaks;
use crate::registry::registry_breaks;

/// A schema in the form that the crate's derived schemas take: an object with
/// a closed sum, an open sum and the clause that pairs it with the closed one,
/// a sum of tagged objects that is open on the wire, a required field named
/// `description`, and an optional field.
fn committed() -> Value {
    json!({
        "type": "object",
        "properties": {
            "code": { "$ref": "#/$defs/Code", "description": "The class." },
            "reason": { "$ref": "#/$defs/OpenReason" },
            "described": { "$ref": "#/$defs/Description" },
            "description": { "type": "string", "minLength": 1 },
            "note": { "type": "string" }
        },
        "required": ["code", "reason", "described", "description"],
        "allOf": [{
            "if": { "properties": { "reason": { "const": "unknown_name" } }, "required": ["reason"] },
            "then": { "properties": { "code": { "const": "usage" } } }
        }],
        "$defs": {
            "Code": { "oneOf": [
                { "type": "string", "const": "usage" },
                { "type": "string", "const": "refused" }
            ] },
            "OpenReason": { "anyOf": [
                { "$ref": "#/$defs/Reason" },
                { "type": "string", "pattern": "^[a-z][a-z0-9_]*$", "description": "The unknown text." }
            ] },
            "Reason": { "oneOf": [
                { "type": "string", "const": "unknown_name" },
                { "type": "string", "const": "unknown_command" }
            ] },
            "Description": { "anyOf": [
                { "oneOf": [
                    { "type": "object", "properties": { "word": { "type": "string" } }, "required": ["word"], "additionalProperties": false },
                    { "type": "object", "properties": { "code": { "$ref": "#/$defs/Code" } }, "required": ["code"], "additionalProperties": false }
                ] },
                { "type": "object", "minProperties": 1, "maxProperties": 1,
                  "propertyNames": { "pattern": "^[a-z][a-z0-9_]*$", "not": { "enum": ["word", "code"] } } }
            ] }
        }
    })
}

/// Returns the committed schema with one change made to it.
fn changed(change: impl FnOnce(&mut Value)) -> Value {
    let mut schema = committed();
    change(&mut schema);
    schema
}

/// Returns what `breaks` finds in the committed schema against `new`.
fn found(new: &Value) -> Vec<String> {
    breaks(&committed(), new)
}

/// Adds a member to the sum of reasons.
fn add_reason(schema: &mut Value) {
    if let Some(members) = schema
        .pointer_mut("/$defs/Reason/oneOf")
        .and_then(Value::as_array_mut)
    {
        members.push(json!({ "type": "string", "const": "claim_held" }));
    }
}

/// Where a field goes among the others.
#[derive(Clone, Copy, Debug)]
enum Place {
    First,
    Last,
}

/// Puts a field that names the sum of reasons directly, so closed on the
/// wire, at `place` among the fields.
fn closed_use(schema: &mut Value, place: Place) {
    let Some(fields) = schema
        .pointer_mut("/properties")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let previous = json!({ "$ref": "#/$defs/Reason" });
    let mut reordered = Map::new();
    if let Place::First = place {
        reordered.insert("previous".to_owned(), previous.clone());
    }
    reordered.append(fields);
    if let Place::Last = place {
        reordered.insert("previous".to_owned(), previous);
    }
    *fields = reordered;
}

/// A field removed breaks a client.
///
/// Scenario: a schema of the crate's form, with an optional field `note`, held
/// against itself with `note` removed.
///
/// Expected behavior:
/// - the one break found is that the field `note` is removed.
#[test]
fn a_field_removed_breaks() {
    let new = changed(|schema| {
        schema["properties"].as_object_mut().unwrap().remove("note");
    });
    assert_eq!(found(&new), ["the shape: the field `note` is removed."]);
}

/// A field whose type changes breaks a client, even when the field is named
/// `description`.
///
/// Scenario: a schema of the crate's form, whose required field `description` is
/// a string, held against itself with that field's type changed to an integer;
/// `description` is also the name of a keyword that only annotates.
///
/// Expected behavior:
/// - the one break found is that the `type` of `description` changed from
///   `"string"` to `"integer"`.
#[test]
fn a_field_s_type_changed_breaks_even_when_the_field_is_named_description() {
    let new = changed(|schema| schema["properties"]["description"]["type"] = json!("integer"));
    assert_eq!(
        found(&new),
        ["the shape.description: `type` changed from `\"string\"` to `\"integer\"`."]
    );
}

/// An optional field made required breaks a client.
///
/// Scenario: a schema of the crate's form, with an optional field `note`, held
/// against itself with `note` made required.
///
/// Expected behavior:
/// - the one break found is that `note` is made required, so a value that an
///   older client holds without it is refused.
#[test]
fn an_optional_field_made_required_breaks() {
    let new = changed(|schema| {
        schema["required"] = json!(["code", "reason", "described", "description", "note"]);
    });
    assert_eq!(
        found(&new),
        [
            "the shape: the field `note` is made required, so a value that an older client holds without it is refused."
        ]
    );
}

/// A required field made optional breaks a client.
///
/// Scenario: a schema of the crate's form, with a required field `description`,
/// held against itself with `description` made optional.
///
/// Expected behavior:
/// - the one break found is that `description` was required and is no longer, so
///   an older client may miss it.
#[test]
fn a_required_field_made_optional_breaks() {
    let new = changed(|schema| schema["required"] = json!(["code", "reason", "described"]));
    assert_eq!(
        found(&new),
        [
            "the shape: the field `description` was required and is no longer, so an older client may miss it."
        ]
    );
}

/// A required field added breaks a client.
///
/// Scenario: a schema of the crate's form, held against itself with a field
/// `count`, an integer, added and made required.
///
/// Expected behavior:
/// - the one break found is that `count` is made required, so a value that an
///   older client holds without it is refused.
#[test]
fn a_required_field_added_breaks() {
    let new = changed(|schema| {
        schema["properties"]["count"] = json!({ "type": "integer" });
        schema["required"] = json!(["code", "reason", "described", "description", "count"]);
    });
    assert_eq!(
        found(&new),
        [
            "the shape: the field `count` is made required, so a value that an older client holds without it is refused."
        ]
    );
}

/// A member taken out of a closed sum breaks a client.
///
/// Scenario: a schema of the crate's form whose closed sum of codes, `usage` and
/// `refused`, is named by two fields, `code` and the field `code` of a tagged
/// member of `described`; held against itself with `refused` taken out of the
/// sum.
///
/// Expected behavior:
/// - the one break found, at the first field that names the sum, `code`, is that
///   `refused` is taken out of the sum.
#[test]
fn a_member_taken_out_of_a_closed_sum_breaks() {
    let new = changed(|schema| {
        schema["$defs"]["Code"]["oneOf"]
            .as_array_mut()
            .unwrap()
            .remove(1);
    });
    // A definition is compared once for each of open and closed, so the
    // second field that names `Code`, inside `described`, adds no line.
    assert_eq!(
        found(&new),
        ["the shape.code: the member `\"refused\"` is taken out of the sum."]
    );
}

/// A member added to a closed sum breaks a client.
///
/// Scenario: a schema of the crate's form whose field `code` names a closed sum of
/// codes, `usage` and `refused`, held against itself with `transient` added to
/// the sum.
///
/// Expected behavior:
/// - the one break found is that, at `code`, `transient` is added to a sum that
///   is closed on the wire, which an older client refuses.
#[test]
fn a_member_added_to_a_closed_sum_breaks() {
    let new = changed(|schema| {
        let members = schema["$defs"]["Code"]["oneOf"].as_array_mut().unwrap();
        members.push(json!({ "type": "string", "const": "transient" }));
    });
    assert_eq!(
        found(&new),
        [
            "the shape.code: the member `\"transient\"` is added to a sum that is closed on the wire, which an older client refuses."
        ]
    );
}

/// A member added to a sum breaks a client where the sum is closed, whether its
/// closed use comes after its open use or before it.
///
/// Scenario: two schemas of the crate's form, whose field `reason` names the sum
/// of reasons open on the wire, and whose field `previous` names the same sum
/// directly, and so closed; each held against itself with `claim_held` added to
/// the sum. What varies is where `previous` stands: last among the fields, or
/// first.
///
/// Expected behavior:
/// - in both, the one break found is that, at `previous`, `claim_held` is added to
///   a sum that is closed on the wire, which an older client refuses.
#[test]
fn a_member_added_where_a_sum_is_closed_breaks_whether_its_closed_use_comes_after_or_before_its_open_use()
 {
    for place in [Place::Last, Place::First] {
        let mut old = committed();
        closed_use(&mut old, place);
        let mut new = old.clone();
        add_reason(&mut new);
        assert_eq!(
            breaks(&old, &new),
            [
                "the shape.previous: the member `\"claim_held\"` is added to a sum that is closed on the wire, which an older client refuses."
            ],
            "the closed use is {place:?}"
        );
    }
}

/// A member taken out of an open sum breaks a client.
///
/// Scenario: a schema of the crate's form whose field `reason` names a sum of
/// reasons, `unknown_name` and `unknown_command`, open on the wire; held against
/// itself with `unknown_name` taken out of the sum.
///
/// Expected behavior:
/// - the one break found is that, at `reason`, `unknown_name` is taken out of the
///   sum.
#[test]
fn a_member_taken_out_of_an_open_sum_breaks() {
    let new = changed(|schema| {
        schema["$defs"]["Reason"]["oneOf"]
            .as_array_mut()
            .unwrap()
            .remove(0);
    });
    assert_eq!(
        found(&new),
        ["the shape.reason: the member `\"unknown_name\"` is taken out of the sum."]
    );
}

/// A sum that stops being open on the wire breaks a client.
///
/// Scenario: a schema of the crate's form whose field `reason` names a sum of
/// reasons beside its member for the unknown, held against itself with `reason`
/// naming the sum alone.
///
/// Expected behavior:
/// - the one break found is that, at `reason`, the sum is no longer open on the
///   wire.
#[test]
fn a_sum_that_stops_being_open_breaks() {
    let new =
        changed(|schema| schema["properties"]["reason"] = json!({ "$ref": "#/$defs/Reason" }));
    assert_eq!(
        found(&new),
        ["the shape.reason: the sum is no longer open on the wire."]
    );
}

/// A member for the unknown that reads otherwise breaks a client.
///
/// Scenario: a schema of the crate's form whose field `reason` names a sum of
/// reasons beside a member for the unknown that reads any text matching
/// `^[a-z][a-z0-9_]*$`, held against itself with that pattern narrowed to
/// `^[a-z]+$`.
///
/// Expected behavior:
/// - the one break found is that, at `reason`, the unknown member changed from a
///   string of the pattern `^[a-z][a-z0-9_]*$` to one of `^[a-z]+$`.
#[test]
fn the_unknown_member_read_otherwise_breaks() {
    let new =
        changed(|schema| schema["$defs"]["OpenReason"]["anyOf"][1]["pattern"] = json!("^[a-z]+$"));
    assert_eq!(
        found(&new),
        [
            "the shape.reason: `the unknown member` changed from `{\"type\":\"string\",\"pattern\":\"^[a-z][a-z0-9_]*$\"}` to `{\"type\":\"string\",\"pattern\":\"^[a-z]+$\"}`."
        ]
    );
}

/// A constraint beside a `$ref`, dropped, breaks a client.
///
/// Scenario: a schema of the crate's form whose field `code` holds `minLength` 1
/// beside its `$ref`, held against the same schema without it.
///
/// Expected behavior:
/// - the one break found is that, at `code`, what stands beside `$ref` changed
///   from `{"minLength":1}` to `{}`.
#[test]
fn a_constraint_beside_a_reference_dropped_breaks() {
    let old = changed(|schema| schema["properties"]["code"]["minLength"] = json!(1));
    let found = breaks(&old, &committed());
    assert_eq!(
        found,
        ["the shape.code: `beside `$ref`` changed from `{\"minLength\":1}` to `{}`."]
    );
}

/// A tagged member taken out of a sum, or changed, breaks a client.
///
/// Scenario: a schema of the crate's form whose field `described` names a sum of
/// tagged objects, open on the wire, whose member tagged `word` holds a field
/// `word`, a string; held against itself after one change: once with that member
/// taken out, once with its field's type changed to an integer.
///
/// Expected behavior:
/// - without the member, the one break found is that, at `described`, the member
///   `word` is taken out of the sum;
/// - with the field retyped, the one break found is that, at the field `word` of
///   the member `word`, `type` changed from `"string"` to `"integer"`.
#[test]
fn a_tagged_member_taken_out_or_changed_breaks() {
    let without = changed(|schema| {
        schema["$defs"]["Description"]["anyOf"][0]["oneOf"]
            .as_array_mut()
            .unwrap()
            .remove(0);
    });
    assert_eq!(
        found(&without),
        ["the shape.described: the member `word` is taken out of the sum."]
    );
    let retyped = changed(|schema| {
        schema["$defs"]["Description"]["anyOf"][0]["oneOf"][0]["properties"]["word"]["type"] =
            json!("integer");
    });
    assert_eq!(
        found(&retyped),
        ["the shape.described#`word`.word: `type` changed from `\"string\"` to `\"integer\"`."]
    );
}

/// A clause that pairs a member, changed, breaks a client.
///
/// Scenario: a schema of the crate's form with a clause that pairs the reason
/// `unknown_name` with the code `usage`, held against itself with the clause
/// pairing it with `refused` instead.
///
/// Expected behavior:
/// - the one break found is that, at the clause of the reason `unknown_name`,
///   its `then` changed from the code `usage` to the code `refused`.
#[test]
fn a_clause_that_pairs_a_member_changed_breaks() {
    let new = changed(|schema| {
        schema["allOf"][0]["then"]["properties"]["code"]["const"] = json!("refused");
    });
    assert_eq!(
        found(&new),
        [
            "the shape#`reason` `\"unknown_name\"`: `then` changed from `{\"properties\":{\"code\":{\"const\":\"usage\"}}}` to `{\"properties\":{\"code\":{\"const\":\"refused\"}}}`."
        ]
    );
}

/// A member added to an open sum, with its clause, does not break a client.
///
/// Scenario: a schema of the crate's form whose field `reason` names a sum of
/// reasons open on the wire, a member of which a clause pairs with a code; held
/// against itself with `claim_held` added to the sum, and a clause that pairs it
/// with the code `refused`.
///
/// Expected behavior:
/// - no break is found.
#[test]
fn a_member_added_to_an_open_sum_with_its_clause_does_not_break() {
    let new = changed(|schema| {
        add_reason(schema);
        schema["allOf"].as_array_mut().unwrap().push(json!({
            "if": { "properties": { "reason": { "const": "claim_held" } }, "required": ["reason"] },
            "then": { "properties": { "code": { "const": "refused" } } }
        }));
    });
    assert_eq!(found(&new), Vec::<String>::new());
}

/// A tagged member added to an open sum does not break a client.
///
/// Scenario: a schema of the crate's form whose field `described` names a sum of
/// tagged objects, `word` and `code`, open on the wire beside a member for the
/// unknown that excludes their keys; held against itself with a member tagged
/// `tree` added, and its key excluded too.
///
/// Expected behavior:
/// - no break is found.
#[test]
fn a_tagged_member_added_to_an_open_sum_does_not_break() {
    let new = changed(|schema| {
        let sum = &mut schema["$defs"]["Description"]["anyOf"];
        sum[0]["oneOf"].as_array_mut().unwrap().push(json!({
            "type": "object", "properties": { "tree": { "type": "object" } }, "required": ["tree"], "additionalProperties": false
        }));
        sum[1]["propertyNames"]["not"]["enum"] = json!(["word", "code", "tree"]);
    });
    assert_eq!(found(&new), Vec::<String>::new());
}

/// An optional field added does not break a client.
///
/// Scenario: a schema of the crate's form, held against itself with an optional
/// field `count`, an integer, added.
///
/// Expected behavior:
/// - no break is found.
#[test]
fn an_optional_field_added_does_not_break() {
    let new = changed(|schema| schema["properties"]["count"] = json!({ "type": "integer" }));
    assert_eq!(found(&new), Vec::<String>::new());
}

/// A change of words alone does not break a client.
///
/// Scenario: a schema of the crate's form, held against itself with the
/// description of its field `code` and its own title in other words.
///
/// Expected behavior:
/// - no break is found.
#[test]
fn a_change_of_words_alone_does_not_break() {
    let new = changed(|schema| {
        schema["properties"]["code"]["description"] = json!("The class of a refusal.");
        schema["title"] = json!("Shape");
    });
    assert_eq!(found(&new), Vec::<String>::new());
}

/// A keyword that the compatibility test does not read must not change.
///
/// Scenario: a schema of the crate's form whose optional field `note` is any
/// string, held against itself with `minLength` 1 added to `note`: a keyword that
/// constrains a value, which the rules do not read one by one, and which must
/// stay as it was.
///
/// Expected behavior:
/// - the one break found is that, at `note`, `minLength` changed from nothing to
///   `1`.
#[test]
fn a_keyword_the_test_does_not_read_must_not_change() {
    let new = changed(|schema| schema["properties"]["note"]["minLength"] = json!(1));
    assert_eq!(
        found(&new),
        ["the shape.note: `minLength` changed from nothing to `1`."]
    );
}

/// A member added to an open sum, with a name that its older catch-all refuses,
/// breaks a client.
///
/// Scenario: a schema of the crate's form whose field `reason` names a sum of
/// reasons open on the wire, beside a member for the unknown that reads only a
/// text matching `^[a-z][a-z0-9_]*$`; held against itself with `Claim-Held`
/// added to the sum.
///
/// Expected behavior:
/// - the one break found is that, at `reason`, `Claim-Held` is added to an open
///   sum, and an older reader's member for the unknown refuses its spelling.
#[test]
fn a_member_added_to_an_open_sum_with_a_name_its_older_catch_all_refuses_breaks() {
    let new = changed(|schema| {
        let members = schema["$defs"]["Reason"]["oneOf"].as_array_mut().unwrap();
        members.push(json!({ "type": "string", "const": "Claim-Held" }));
    });
    assert_eq!(
        found(&new),
        [
            "the shape.reason: the member `\"Claim-Held\"` is added to an open sum, and an older reader's member for the unknown refuses its spelling."
        ]
    );
}

/// A tagged member added with a key that its older catch-all refuses breaks a
/// client.
///
/// Scenario: a schema of the crate's form whose field `described` names a sum of
/// tagged objects open on the wire, beside a member for the unknown that reads
/// only a key matching `^[a-z][a-z0-9_]*$`; held against itself with a member
/// tagged `Event` added, and its key excluded from the member for the unknown.
///
/// Expected behavior:
/// - the one break found is that, at `described`, the member `Event` is added to
///   an open sum, and an older reader's member for the unknown refuses its
///   spelling.
#[test]
fn a_tagged_member_added_with_a_key_its_older_catch_all_refuses_breaks() {
    let new = changed(|schema| {
        let sum = &mut schema["$defs"]["Description"]["anyOf"];
        sum[0]["oneOf"].as_array_mut().unwrap().push(json!({
            "type": "object", "properties": { "Event": { "type": "object" } }, "required": ["Event"], "additionalProperties": false
        }));
        sum[1]["propertyNames"]["not"]["enum"] = json!(["word", "code", "Event"]);
    });
    assert_eq!(
        found(&new),
        [
            "the shape.described: the member `Event` is added to an open sum, and an older reader's member for the unknown refuses its spelling."
        ]
    );
}

/// A catch-all that stops excluding a known member breaks a client.
///
/// Scenario: a schema of the crate's form whose field `described` names a sum of
/// tagged objects, `word` and `code`, beside a member for the unknown that
/// excludes both keys; held against itself with the member for the unknown
/// excluding `code` alone.
///
/// Expected behavior:
/// - the one break found is that, at `described`, the member for the unknown no
///   longer excludes `word`, so it reads that member's key with any value.
#[test]
fn a_catch_all_that_stops_excluding_a_known_member_breaks() {
    let new = changed(|schema| {
        schema["$defs"]["Description"]["anyOf"][1]["propertyNames"]["not"]["enum"] =
            json!(["code"]);
    });
    assert_eq!(
        found(&new),
        [
            "the shape.described: the member for the unknown no longer excludes `word`, so it reads that member's key with any value."
        ]
    );
}

/// A registry in the form of `registry.v1.json`: two codes and two reasons.
fn registry() -> Value {
    json!({
        "codes": [
            { "name": "usage", "exit_class": 2, "meaning": "The command was called in a form it does not take." },
            { "name": "not_found", "exit_class": 3, "meaning": "What the command was asked about does not exist." }
        ],
        "reasons": [
            { "name": "unknown_command", "code": "usage", "message": "m", "causes": "c", "fix": "f",
              "details": { "command": "The command, as it was called." } },
            { "name": "invalid_value", "code": "usage", "message": "m", "causes": "c", "fix": "f",
              "details": { "option": "o", "value": "v", "expected": "e" } }
        ]
    })
}

/// Returns what `registry_breaks` finds in the registry against the registry with one change.
fn registry_found(change: impl FnOnce(&mut Value)) -> Vec<String> {
    let mut new = registry();
    change(&mut new);
    registry_breaks(&registry(), &new)
}

/// A reason that leaves the registry, or changes its code, breaks the registry.
///
/// Scenario: a registry of two codes and two reasons, `unknown_command` and
/// `invalid_value`, both under the code `usage`, held against itself after one
/// change: once with `invalid_value` taken out, once with the code of
/// `unknown_command` changed from `usage` to `not_found`.
///
/// Expected behavior:
/// - without `invalid_value`, the one break found is that the reason
///   `invalid_value` leaves the registry;
/// - with `unknown_command` under `not_found`, the one break found is that the
///   reason `unknown_command` changes its code from `usage` to `not_found`.
#[test]
fn a_reason_that_leaves_or_changes_its_code_breaks_the_registry() {
    assert_eq!(
        registry_found(|registry| {
            registry["reasons"].as_array_mut().unwrap().remove(1);
        }),
        ["the reason \"invalid_value\" leaves the registry."]
    );
    assert_eq!(
        registry_found(|registry| registry["reasons"][0]["code"] = json!("not_found")),
        ["the reason \"unknown_command\" changes its code from \"usage\" to \"not_found\"."]
    );
}

/// A key that a reason loses, renames or gains breaks the registry.
///
/// Scenario: a registry of two codes and two reasons, `unknown_command` with the
/// key `command` and `invalid_value` with the keys `option`, `value` and
/// `expected`, held against itself after one change: once with `invalid_value`
/// without `value`, once with `command` renamed `path`, once with
/// `unknown_command` given a key `near` as well.
///
/// Expected behavior:
/// - without `value`, the one break found is that the reason `invalid_value`
///   loses its key `value`;
/// - with `command` renamed, two breaks are found, in order: the reason
///   `unknown_command` loses its key `command`, and it gains the key `path`,
///   which an older writer's line lacks, so a newer reader refuses it;
/// - with `near` added, the one break found is that the reason `unknown_command`
///   gains the key `near`, which an older writer's line lacks, so a newer reader
///   refuses it.
#[test]
fn a_key_that_a_reason_loses_renames_or_gains_breaks_the_registry() {
    assert_eq!(
        registry_found(|registry| {
            registry["reasons"][1]["details"]
                .as_object_mut()
                .unwrap()
                .remove("value");
        }),
        ["the reason \"invalid_value\" loses its key `value`."]
    );
    assert_eq!(
        registry_found(
            |registry| registry["reasons"][0]["details"] = json!({ "path": "The path." })
        ),
        [
            "the reason \"unknown_command\" loses its key `command`.",
            "the reason \"unknown_command\" gains the key `path`, which an older writer's line lacks, so a newer reader refuses it."
        ]
    );
    assert_eq!(
        registry_found(|registry| registry["reasons"][0]["details"]["near"] = json!("A later key.")),
        [
            "the reason \"unknown_command\" gains the key `near`, which an older writer's line lacks, so a newer reader refuses it."
        ]
    );
}

/// A code that leaves the registry, or changes its exit class, breaks the registry.
///
/// Scenario: a registry of two codes, `usage` and `not_found`, and two
/// reasons, held against itself after one change: once with the code `usage`
/// taken out, once with the exit class of `not_found` changed from 3 to 4.
///
/// Expected behavior:
/// - without `usage`, the one break found is that the code `usage` leaves the
///   registry;
/// - with `not_found` at 4, the one break found is that the code `not_found`
///   changes its exit class from 3 to 4.
#[test]
fn a_code_that_leaves_or_changes_its_exit_class_breaks_the_registry() {
    assert_eq!(
        registry_found(|registry| {
            registry["codes"].as_array_mut().unwrap().remove(0);
        }),
        ["the code \"usage\" leaves the registry."]
    );
    assert_eq!(
        registry_found(|registry| registry["codes"][1]["exit_class"] = json!(4)),
        ["the code \"not_found\" changes its exit class from 3 to 4."]
    );
}

/// A reason or a code given twice breaks the registry.
///
/// Scenario: a registry of two codes and two reasons, held against itself with
/// the reason `unknown_command` given a second time, under the code `refused`,
/// and the code `not_found` given a second time.
///
/// Expected behavior:
/// - two breaks are found, in order: the code `not_found` is given twice, so a
///   client may read either; and the reason `unknown_command` is given twice, so
///   a client may read either.
#[test]
fn a_reason_or_a_code_given_twice_breaks_the_registry() {
    assert_eq!(
        registry_found(|registry| {
            let mut again = registry["reasons"][0].clone();
            again["code"] = json!("refused");
            registry["reasons"].as_array_mut().unwrap().push(again);
            let code = registry["codes"][1].clone();
            registry["codes"].as_array_mut().unwrap().push(code);
        }),
        [
            "the code \"not_found\" is given twice, so a client may read either.",
            "the reason \"unknown_command\" is given twice, so a client may read either."
        ]
    );
}

/// Words changed, and a reason added with its keys, do not break the registry.
///
/// Scenario: a registry of two codes and two reasons, held against itself with a
/// reason's message, a code's meaning and the meaning of a declared key in other
/// words, and the reason `claim_held` added, under the code `refused`, with no
/// keys.
///
/// Expected behavior:
/// - no break is found.
#[test]
fn words_and_a_reason_added_with_its_keys_do_not_break_the_registry() {
    assert_eq!(
        registry_found(|registry| {
            registry["reasons"][0]["message"] = json!("Other words.");
            registry["codes"][0]["meaning"] = json!("Other words.");
            registry["reasons"][0]["details"]["command"] = json!("Other words.");
            registry["reasons"].as_array_mut().unwrap().push(json!({
                "name": "claim_held", "code": "refused", "message": "m", "causes": "c", "fix": "f", "details": {}
            }));
        }),
        Vec::<String>::new()
    );
}
