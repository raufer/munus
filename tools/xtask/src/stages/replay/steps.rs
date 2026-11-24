// SPDX-License-Identifier: Apache-2.0
//! What a vector records, as the floor compares two vectors: its steps and the model's test it
//! was recorded from.
//!
//! The steps of a vector are its lines as JSON values, blank lines skipped, with the head's
//! `vector` (its name) and `scenario` (its test, which a renamed test changes) taken out: so a
//! vector renamed, or recorded again from a renamed test, holds the same steps. An object's keys
//! are compared without regard to their order, which the recorder takes from the model's own
//! and which a change to the model may move; a number by its value, so `10` and `10.0` are the
//! same, as the kit's own "the same" has it (`docs/kit.md`). Everything else is compared
//! exactly, the head's `settings` with it: an absent setting is the specification's default,
//! and `null` no line. A file that is not JSON lines, or whose first line is no object, holds
//! no steps, and no other file holds the same.

use serde_json::{Map, Number, Value};

/// The folder of the model the kit is recorded from, from the root, which a vector's `scenario`
/// is relative to.
pub const MODEL: &str = "models/reference/";

/// What one vector records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    /// Its steps, in one canonical text; `None` for a file that holds none.
    pub steps: Option<String>,
    /// The model's test it was recorded from, as `TEST-016` names a test,
    /// `models/reference/tests/<file>.py::<test>`, its parameters dropped; `None` where its head
    /// names none.
    pub test: Option<String>,
}

/// Returns what the vector in `text` records.
#[must_use]
pub fn recorded(text: &str) -> Recorded {
    let lines: Option<Vec<Value>> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).ok())
        .collect();
    let Some(mut values) = lines else {
        return Recorded {
            steps: None,
            test: None,
        };
    };
    let Some(Value::Object(head)) = values.first_mut() else {
        return Recorded {
            steps: None,
            test: None,
        };
    };
    let recorded_from = head
        .get("scenario")
        .and_then(Value::as_str)
        .map(|scenario| {
            let function = scenario.split_once('[').map_or(scenario, |(name, _)| name);
            format!("{MODEL}{function}")
        });
    head.remove("vector");
    head.remove("scenario");
    let mut steps = String::new();
    for value in &values {
        canonical(value, &mut steps);
        steps.push('\n');
    }
    Recorded {
        steps: Some(steps),
        test: recorded_from,
    }
}

/// Writes `value` into `out` in one text for all values that are the same: an object's keys in
/// their order, and a number that is whole as a whole number.
fn canonical(value: &Value, out: &mut String) {
    match value {
        Value::Object(map) => object(map, out),
        Value::Array(items) => {
            out.push('[');
            for (at, item) in items.iter().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                canonical(item, out);
            }
            out.push(']');
        }
        Value::Number(number) => out.push_str(&plain(number)),
        Value::String(_) | Value::Bool(_) | Value::Null => out.push_str(&value.to_string()),
    }
}

/// Returns `number` as one text for all numbers of its value: a whole number as an integer,
/// whether JSON wrote it `10` or `10.0`; any other as JSON writes it.
fn plain(number: &Number) -> String {
    if let Some(int) = number.as_i64() {
        return int.to_string();
    }
    if let Some(int) = number.as_u64() {
        return int.to_string();
    }
    match number.as_f64() {
        // Below 2^53 every whole float is an integer exactly, and `-0.0` is `0`.
        Some(float)
            if float.trunc().to_bits() == float.to_bits()
                && float.abs() < 9_007_199_254_740_992.0 =>
        {
            format!("{:.0}", float + 0.0)
        }
        Some(_) | None => number.to_string(),
    }
}

/// Writes the object `map` into `out`, its keys in their order.
fn object(map: &Map<String, Value>, out: &mut String) {
    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort();
    out.push('{');
    for (at, key) in keys.into_iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        out.push_str(&Value::String(key.clone()).to_string());
        out.push(':');
        if let Some(value) = map.get(key) {
            canonical(value, out);
        }
    }
    out.push('}');
}
