// SPDX-License-Identifier: Apache-2.0
//! The form of a vector: the committed schemas are what the types give, every line of the
//! tool's own vectors meets them, and the line written to break them does not and is refused
//! before anything is replayed, with its line and what is wrong.

use replay::form::{self, Refused};
use serde_json::Value;

/// The committed schema of a line, and of a read's answer.
const LINE: &str = include_str!("../../schemas/line.v1.json");
const ANSWER: &str = include_str!("../../schemas/answer.v1.json");

#[test]
fn the_committed_schemas_are_what_the_types_give() {
    let [(line_path, line), (answer_path, answer)] = form::schemas();

    assert_eq!(line_path, "schemas/line.v1.json");
    assert_eq!(answer_path, "schemas/answer.v1.json");
    assert!(
        LINE == format!("{}\n", serde_json::to_string_pretty(&line).unwrap())
            && ANSWER == format!("{}\n", serde_json::to_string_pretty(&answer).unwrap()),
        "a committed schema is stale: run `cargo run -p replay --example schema`, which rewrites it from the types of `replay::form`"
    );
}

#[test]
fn every_line_of_the_tool_s_own_vectors_meets_the_schema_but_the_one_written_to_break_it() {
    let schema: Value = serde_json::from_str(LINE).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let mut broken = Vec::new();

    for (name, text) in crate::VECTORS {
        for (index, line) in text.lines().enumerate() {
            let value: Value = serde_json::from_str(line).unwrap();
            if !validator.is_valid(&value) {
                broken.push((name, index + 1));
            }
        }
    }

    assert_eq!(broken, [("breaks-the-form", 3)]);
}

#[test]
fn a_line_not_in_the_form_is_refused_with_its_line_and_what_is_wrong() {
    let refused = form::read(crate::vector("breaks-the-form")).unwrap_err();

    assert_eq!(refused.line, 3);
    assert!(
        refused
            .what
            .starts_with("The line is not a step: invalid type: string \"two\""),
        "{}",
        refused.what
    );
    assert_eq!(
        form::read(
            "{\"vector\": \"v\"}\n\n{\"step\": 2, \"do\": \"time\", \"expect\": {\"outcome\": \"ok\", \"entries\": []}}\n"
        )
        .err(),
        Some(Refused {
            line: 3,
            what: "The step is numbered 2, and the steps are numbered from 1 in order, so it is 1."
                .to_owned()
        })
    );
    assert_eq!(
        form::read("").unwrap_err().what,
        "The vector is empty: it holds no head."
    );
    assert!(
        form::read("not json")
            .unwrap_err()
            .what
            .starts_with("The line is not JSON: ")
    );
    let query = "{\"vector\": \"v\"}\n{\"step\": 1, \"do\": \"time\", \"expect\": {\"outcome\": \"ok\", \"entries\": [], \"reads\": [{\"read\": {\"task\": \"@t\", \"seat\": \"s\"}, \"answer\": null}]}}\n";
    assert!(
        form::read(query)
            .unwrap_err()
            .what
            .contains("is no kind of read")
    );
}

#[test]
fn a_field_the_format_gains_is_passed_on_to_the_driver_as_it_is() {
    let text = "{\"vector\": \"v\", \"later\": 1}\n{\"step\": 1, \"do\": \"act\", \"act\": \"send\", \"seat\": \"agent/ana\", \"door\": {\"push\": true}, \"expect\": {\"outcome\": \"ok\", \"entries\": [{\"generation\": 1, \"revision\": 1, \"time\": 0, \"author\": \"plane\", \"act\": \"hand\", \"declared\": [], \"outcome\": \"applied\", \"effects\": [{\"kind\": \"task\", \"id\": \"@task1\", \"generation\": 2}]}]}}\n";

    let read = form::read(text).unwrap();

    let input = &read.steps.first().unwrap().input;
    assert_eq!(
        input.keys().collect::<Vec<_>>(),
        ["do", "act", "seat", "door"]
    );
}
