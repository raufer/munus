// SPDX-License-Identifier: Apache-2.0
//! Whether a client written against one registry can read a later one.
//!
//! The rules: a reason never leaves and never changes its code, and its
//! declared keys are fixed when it is added, so that it never loses, renames
//! or gains one; a code never leaves and never changes its exit class; the
//! words may change, and reasons and codes may be added, each once. A key is never added
//! to a reason, because a reader refuses a known reason without each key it
//! declares, and so would refuse every line of an older writer.
//! The example `schemas` includes this file too, and refuses to write a
//! registry that breaks the one committed.

use serde_json::Value;

/// Returns each way in which the registry `new` breaks a client written
/// against the registry `old`, one sentence each.
pub fn registry_breaks(old: &Value, new: &Value) -> Vec<String> {
    let mut found = Vec::new();
    let entries = |registry: &Value, list: &str| -> Vec<Value> {
        registry
            .get(list)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let named = |entries: &[Value], name: &Value| -> Option<Value> {
        entries
            .iter()
            .find(|entry| entry.get("name") == Some(name))
            .cloned()
    };
    for (list, kind) in [("codes", "code"), ("reasons", "reason")] {
        let listed = entries(new, list);
        for (at, entry) in listed.iter().enumerate() {
            let name = entry.get("name");
            if listed
                .iter()
                .take(at)
                .any(|before| before.get("name") == name)
            {
                found.push(format!(
                    "the {kind} {} is given twice, so a client may read either.",
                    name.unwrap_or(&Value::Null)
                ));
            }
        }
    }
    let new_codes = entries(new, "codes");
    for code in entries(old, "codes") {
        let name = code.get("name").cloned().unwrap_or(Value::Null);
        match named(&new_codes, &name) {
            None => found.push(format!("the code {name} leaves the registry.")),
            Some(now) if now.get("exit_class") != code.get("exit_class") => found.push(format!(
                "the code {name} changes its exit class from {} to {}.",
                code.get("exit_class").unwrap_or(&Value::Null),
                now.get("exit_class").unwrap_or(&Value::Null)
            )),
            Some(_) => {}
        }
    }
    let new_reasons = entries(new, "reasons");
    for reason in entries(old, "reasons") {
        let name = reason.get("name").cloned().unwrap_or(Value::Null);
        let Some(now) = named(&new_reasons, &name) else {
            found.push(format!("the reason {name} leaves the registry."));
            continue;
        };
        if now.get("code") != reason.get("code") {
            found.push(format!(
                "the reason {name} changes its code from {} to {}.",
                reason.get("code").unwrap_or(&Value::Null),
                now.get("code").unwrap_or(&Value::Null)
            ));
        }
        let keys = |entry: &Value| -> Vec<String> {
            entry
                .get("details")
                .and_then(Value::as_object)
                .map_or_else(Vec::new, |details| details.keys().cloned().collect())
        };
        let (was_keys, now_keys) = (keys(&reason), keys(&now));
        for key in &was_keys {
            if !now_keys.contains(key) {
                found.push(format!("the reason {name} loses its key `{key}`."));
            }
        }
        for key in &now_keys {
            if !was_keys.contains(key) {
                found.push(format!(
                    "the reason {name} gains the key `{key}`, which an older writer's line lacks, so a newer reader refuses it."
                ));
            }
        }
    }
    found
}
