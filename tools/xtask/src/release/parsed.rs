// SPDX-License-Identifier: Apache-2.0
//! The workflow as the YAML parser of `cargo xtask ci shape` reads it, which
//! the stage's rules judge: a key however it is quoted, a value however it is
//! spelled. Only a finding's line is looked up in the text.

use serde_json::{Map, Value};

use crate::ci::shape::parse;

/// The workflow's document, or why it cannot be read.
///
/// # Errors
///
/// Returns the parser's reason when the text is not one YAML document.
pub fn document(text: &str) -> Result<Value, String> {
    parse(text)
}

/// The jobs of a document, by id, in the document's order.
#[must_use]
pub fn jobs(document: &Value) -> Vec<(&str, &Value)> {
    document
        .get("jobs")
        .and_then(Value::as_object)
        .map_or_default(|jobs| jobs.iter().map(|(id, job)| (id.as_str(), job)).collect())
}

/// A job's steps.
#[must_use]
pub fn steps(job: &Value) -> &[Value] {
    job.get("steps")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// The lines a step's `run` executes: each line trimmed, with blank lines and
/// whole-line comments left out.
#[must_use]
pub fn executed(step: &Value) -> Vec<&str> {
    step.get("run")
        .and_then(Value::as_str)
        .map_or_default(|run| {
            run.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .collect()
        })
}

/// The first step of `job` with an executed line that holds `text`, by its
/// index.
#[must_use]
pub fn step_running(job: &Value, text: &str) -> Option<usize> {
    steps(job)
        .iter()
        .position(|step| executed(step).iter().any(|line| line.contains(text)))
}

/// Where `job` first executes a line that holds `text`: its step's index and
/// the line's index in that step.
#[must_use]
pub fn position(job: &Value, text: &str) -> Option<(usize, usize)> {
    steps(job).iter().enumerate().find_map(|(index, step)| {
        executed(step)
            .iter()
            .position(|line| line.contains(text))
            .map(|line| (index, line))
    })
}

/// Every string of a value, its keys among them.
#[must_use]
pub fn strings(value: &Value) -> Vec<&str> {
    match value {
        Value::String(text) => vec![text.as_str()],
        Value::Array(items) => items.iter().flat_map(strings).collect(),
        Value::Object(map) => map
            .iter()
            .flat_map(|(key, value)| std::iter::once(key.as_str()).chain(strings(value)))
            .collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) => Vec::new(),
    }
}

/// A value as a list of strings: a string alone, or an array of them.
#[must_use]
pub fn names(value: Option<&Value>) -> Vec<&str> {
    match value {
        Some(Value::String(one)) => vec![one.as_str()],
        Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// A job's permissions, as a map; an empty one when it states none.
#[must_use]
pub fn permissions(job: &Value) -> Map<String, Value> {
    job.get("permissions")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// The line of the text where the job `id` starts, for a finding; line 1
/// when it is not found.
#[must_use]
pub fn line_of_job(text: &str, id: &str) -> u32 {
    text.lines()
        .position(|line| {
            let key = line.trim_end();
            key == format!("  {id}:")
                || key == format!("  '{id}':")
                || key == format!("  \"{id}\":")
        })
        .map_or(1, |index| u32::try_from(index + 1).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::{document, executed, jobs, names, strings};

    /// A step's executed lines leave out comments and blank lines.
    ///
    /// Scenario: a workflow of one job whose one step runs a comment line, a
    /// blank line and `echo one`.
    ///
    /// Expected behavior:
    /// - the step's executed lines are `echo one` alone, the whole list;
    /// - among the document's strings is one that holds `echo one`;
    /// - a key that the job does not hold names nothing.
    #[test]
    fn a_step_s_executed_lines_leave_out_comments_and_blank_lines() {
        let text = "jobs:\n  a:\n    steps:\n      - run: |\n          # python3 -I x.py check\n\n          echo one\n";
        let parsed = document(text).unwrap_or_default();
        let (_, job) = jobs(&parsed)[0];
        let step = &job["steps"][0];

        assert_eq!(executed(step), ["echo one"]);
        assert!(
            strings(&parsed)
                .iter()
                .any(|text| text.contains("echo one"))
        );
        assert_eq!(names(job.get("missing")), Vec::<&str>::new());
    }
}
