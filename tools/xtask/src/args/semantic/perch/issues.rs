// SPDX-License-Identifier: Apache-2.0
//! The issues of perch's scan, read in the shapes its package writes them.
//!
//! Each issue has one of two shapes, both with the unit's `path`, `line`
//! and `name`. A check, of a rule
//! asked of a test, a file, a unit with a `context`, or a search, carries
//! `lint`: the `rule` and how sure perch is of its break, `broken`. A read
//! of a method carries the answer of each rule asked of it under the rule's
//! own name: how sure perch is that the rule holds, so that its break is one
//! less that answer, raised only past the rule's floor (its `min`, by the
//! longest prefix of the read's `model` where `min` is a map, and never
//! below perch's own 50%), as perch raises it. An issue the tool cannot read
//! in either shape, or that holds no break, makes the answer a failed tool.
//! What a read cannot show: a rule that states its own `issue` or a `when`,
//! which perch raises otherwise; the form of the rules states neither.

use serde_json::Value;

use super::super::rules::{RULES, Rule};
use super::Break;

/// The floor perch holds a break to in a scan given no `--min`: its own 50%.
const SCAN_FLOOR: f64 = 0.5;

/// The breaks of `rules` that one issue of perch's scan lists, in either of
/// its shapes, or the words that say what it lacks.
pub(super) fn issue(item: &Value, rules: &[Rule]) -> Result<Vec<Break>, String> {
    let line = item
        .get("line")
        .and_then(Value::as_u64)
        .and_then(|line| u32::try_from(line).ok());
    let (Some(path), Some(line), Some(name)) = (
        item.get("path").and_then(Value::as_str),
        line,
        item.get("name").and_then(Value::as_str),
    ) else {
        return Err("with no `path`, `line` or `name`".to_owned());
    };
    let broken = |rule: &str, sure: f64| Break {
        rule: rule.to_owned(),
        path: path.to_owned(),
        line,
        name: name.to_owned(),
        sure,
    };
    let mut breaks = Vec::new();
    if let Some(lint) = item.get("lint") {
        let rule = lint.get("rule").and_then(Value::as_str);
        let Some((rule, sure)) = rule.zip(lint.get("broken").and_then(Value::as_f64)) else {
            return Err("whose `lint` names no `rule` or no `broken`".to_owned());
        };
        breaks.push(broken(rule, sure));
    }
    let model = item.get("model").and_then(Value::as_str);
    for rule in rules {
        let Some(answer) = item.get(&rule.name) else {
            continue;
        };
        let Some(holds) = answer.as_f64() else {
            return Err(format!(
                "whose answer of the rule `{}` is not a number",
                rule.name
            ));
        };
        let Some(floor) = floor(&rule.min, model) else {
            return Err(format!(
                "with an answer of the rule `{}`, whose `min` gives no floor for the read's model",
                rule.name
            ));
        };
        if 1.0 - holds > floor {
            breaks.push(broken(&rule.name, 1.0 - holds));
        }
    }
    if breaks.is_empty() {
        return Err(format!(
            "that holds no break of a rule of `{RULES}/` past its floor"
        ));
    }
    Ok(breaks)
}

/// The floor that a break of a rule must pass in a scan, as perch reads the
/// rule's `min`: a percentage, or a map from a model's prefix to one, where
/// the longest prefix of `model` wins and `default` stands for no prefix;
/// never below [`SCAN_FLOOR`]. None where `min` is neither, or the map gives
/// none.
fn floor(min: &Value, model: Option<&str>) -> Option<f64> {
    let own = match min {
        Value::Null => 0.0,
        Value::Number(number) => number.as_f64()?,
        Value::Object(floors) => {
            let longest = floors
                .keys()
                .filter(|prefix| {
                    *prefix != "default"
                        && model.is_some_and(|model| model.starts_with(prefix.as_str()))
                })
                .max_by_key(|prefix| prefix.len());
            floors
                .get(longest.map_or("default", String::as_str))?
                .as_f64()?
        }
        Value::Bool(_) | Value::String(_) | Value::Array(_) => return None,
    };
    Some((own / 100.0).max(SCAN_FLOOR))
}
