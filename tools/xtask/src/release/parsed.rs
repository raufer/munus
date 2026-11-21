// SPDX-License-Identifier: Apache-2.0
//! The workflow as the YAML parser of `cargo xtask ci shape` reads it, which
//! the stage's rules judge: a key however it is quoted, a value however it is
//! spelled. Only a finding's line is looked up in the text. The stage reads
//! no merge key, anchor or alias: each makes one part of the text stand for
//! another, which the rules would then judge only as this parser expands it,
//! so a document that holds one is not read, and is a finding.

use serde_json::{Map, Value};

/// The workflow's document, or why it cannot be read.
///
/// # Errors
///
/// Returns the parser's reason when the text is not one YAML document, or
/// holds a merge key, an anchor or an alias.
pub fn document(text: &str) -> Result<Value, String> {
    serde_saphyr::from_str_with_options::<Value>(
        text,
        serde_saphyr::options! {
            strict_booleans: true,
            merge_keys: serde_saphyr::MergeKeyPolicy::Error,
            budget: serde_saphyr::budget! { max_anchors: 0, max_aliases: 0 },
        },
    )
    .map_err(|error| error.to_string())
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

/// The lines a step's `run` executes: each line with its ASCII white space
/// trimmed, as the shell splits words on it alone (a no-break space stays,
/// as part of the word it ends), with blank lines and whole-line comments left
/// out.
#[must_use]
pub fn executed(step: &Value) -> Vec<&str> {
    step.get("run")
        .and_then(Value::as_str)
        .map_or_default(|run| {
            run.lines()
                .map(|line| line.trim_matches(|c: char| c.is_ascii_whitespace()))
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

/// The expressions of a string: each `${{ … }}` in it, ended as GitHub
/// ends one, at the first `}}` outside a single-quoted string (in which `''`
/// is a quote); one left open runs to the string's end.
#[must_use]
pub fn spans(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find("${{") {
        let inside = rest.get(open + 3..).unwrap_or_default();
        let end = close(inside).unwrap_or(inside.len());
        found.push(inside.get(..end).unwrap_or(inside));
        rest = inside.get(end..).unwrap_or_default();
    }
    found
}

/// Where the `}}` that ends an expression stands in `text`, a quoted
/// string's text skipped.
fn close(text: &str) -> Option<usize> {
    let mut chars = text.char_indices().peekable();
    let mut quoted = false;
    // A doubled quote inside a string closes it and opens it again at once,
    // with nothing between, so each quote turns the string on or off.
    while let Some((at, c)) = chars.next() {
        if c == '\'' {
            quoted = !quoted;
        } else if !quoted && c == '}' && chars.peek().is_some_and(|(_, next)| *next == '}') {
            return Some(at);
        }
    }
    None
}

/// The expressions of a value of `if:`, which GitHub reads as an expression
/// whole when it holds no `${{ … }}`.
#[must_use]
pub fn condition(text: &str) -> Vec<&str> {
    let found = spans(text);
    if found.is_empty() { vec![text] } else { found }
}

/// Each value of `if:` in a document, at any depth.
#[must_use]
pub fn conditions(value: &Value) -> Vec<&str> {
    match value {
        Value::Object(map) => map
            .iter()
            .flat_map(|(key, inner)| {
                let own = if key == "if" { inner.as_str() } else { None };
                own.into_iter().chain(conditions(inner))
            })
            .collect(),
        Value::Array(items) => items.iter().flat_map(conditions).collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => Vec::new(),
    }
}

/// Each name that heads a path in an expression, as a context does: not
/// after a `.`, and not inside a quoted string (in which `''` is a quote);
/// each with the text that follows it.
#[must_use]
pub fn heads(expression: &str) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    let mut chars = expression.char_indices().peekable();
    let mut before = ' ';
    while let Some((at, c)) = chars.next() {
        if c == '\'' {
            while let Some((_, inner)) = chars.next() {
                if inner == '\'' && chars.next_if(|(_, next)| *next == '\'').is_none() {
                    break;
                }
            }
            before = '\'';
        } else if c.is_ascii_alphabetic() || c == '_' {
            let mut end = at + c.len_utf8();
            while let Some((index, next)) = chars
                .next_if(|(_, next)| next.is_ascii_alphanumeric() || *next == '_' || *next == '-')
            {
                end = index + next.len_utf8();
            }
            if before != '.' {
                found.push((
                    expression.get(at..end).unwrap_or_default(),
                    expression.get(end..).unwrap_or_default(),
                ));
            }
            before = 'a';
        } else if !c.is_whitespace() {
            before = c;
        }
    }
    found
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
    use serde_json::{Map, Value, json};
    use toml::de::DeTable;

    use super::{document, executed, jobs, names, spans, strings};

    /// The tool's own manifest, as the tree holds it.
    const MANIFEST: &str = include_str!("../../Cargo.toml");

    /// A map built in one order reads back in that order.
    ///
    /// Scenario: a JSON map built by inserting `b`, `a` and `c`, in that
    /// order; and a workflow whose jobs are written `b`, `a`, `c`, read as the
    /// stage `release` reads every workflow.
    ///
    /// Expected behavior:
    /// - the built map's keys read `b`, `a`, `c`;
    /// - its text is `{"b":1,"a":2,"c":3}`;
    /// - the workflow's jobs read `b`, `a`, `c`.
    #[test]
    fn a_map_built_in_one_order_reads_back_in_that_order() {
        let mut built = Map::new();
        for (key, value) in [("b", 1), ("a", 2), ("c", 3)] {
            built.insert(key.to_owned(), json!(value));
        }
        let workflow = "jobs:\n  b:\n    steps: []\n  a:\n    steps: []\n  c:\n    steps: []\n";

        let parsed = document(workflow).unwrap_or_default();

        assert_eq!(built.keys().collect::<Vec<_>>(), ["b", "a", "c"]);
        assert_eq!(Value::Object(built).to_string(), r#"{"b":1,"a":2,"c":3}"#);
        assert_eq!(
            jobs(&parsed)
                .into_iter()
                .map(|(id, _)| id)
                .collect::<Vec<_>>(),
            ["b", "a", "c"]
        );
    }

    /// The tool's manifest states the order of its maps itself, under
    /// `[dependencies]`.
    ///
    /// Scenario: the tool's own `Cargo.toml`. A test reads the manifest
    /// because the test of a map's order cannot see every build: built with
    /// the workspace, the tool's JSON library takes `preserve_order` from
    /// `munus-wire` and `replay`, and a feature stated under
    /// `[dev-dependencies]` alone reaches the build of the tool's tests but
    /// not the build that `cargo xtask` runs. The manifest alone says which
    /// order the tool that judges a change holds.
    ///
    /// Expected behavior:
    /// - `serde_json` under `[dependencies]` names the feature
    ///   `preserve_order`.
    #[test]
    fn the_tool_s_manifest_states_the_order_of_its_maps_itself() {
        let features: Vec<String> = DeTable::parse(MANIFEST)
            .ok()
            .and_then(|manifest| {
                let listed = manifest
                    .get_ref()
                    .get("dependencies")?
                    .get_ref()
                    .as_table()?
                    .get("serde_json")?
                    .get_ref()
                    .as_table()?
                    .get("features")?
                    .get_ref()
                    .as_array()?
                    .iter()
                    .filter_map(|feature| feature.get_ref().as_str().map(str::to_owned))
                    .collect();
                Some(listed)
            })
            .unwrap_or_default();

        assert!(
            features.iter().any(|feature| feature == "preserve_order"),
            "the tool's `serde_json` under `[dependencies]` names `preserve_order`; its features are {features:?}"
        );
    }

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

    /// A line keeps the white space that the shell keeps in a word, an
    /// expression ends where GitHub ends it, and a document with a merge key,
    /// an anchor or an alias is not read.
    ///
    /// Scenario: a step whose one line ends in a no-break space after two
    /// ASCII spaces; then, apart, a job that takes a key by a merge key, one
    /// whose step is an anchor, and one whose step is an alias of it; and a
    /// string of three expressions, two holding `}}` in a quoted string.
    ///
    /// Expected behavior:
    /// - the step's executed line ends in the no-break space, the ASCII
    ///   spaces around it trimmed;
    /// - an expression ends at the first `}}` outside a quoted string, a
    ///   doubled quote inside one, and one left open runs to the end;
    /// - each of the other three documents is not read.
    #[test]
    fn a_no_break_space_stays_an_expression_ends_where_github_ends_it_and_an_alias_is_not_read() {
        let text = "jobs:\n  a:\n    steps:\n      - run: \"echo one\u{a0}  \"\n";
        let parsed = document(text).unwrap_or_default();
        let (_, job) = jobs(&parsed)[0];

        assert_eq!(executed(&job["steps"][0]), ["echo one\u{a0}"]);
        assert_eq!(
            spans("a ${{ '}}' && secrets.X }} b ${{ 'it''s }}' }} c ${{ open"),
            [" '}}' && secrets.X ", " 'it''s }}' ", " open"]
        );
        for other in [
            "jobs:\n  a:\n    <<: { timeout-minutes: 1 }\n",
            "jobs:\n  a:\n    steps:\n      - &one { run: make }\n",
            "x: &one { run: make }\njobs:\n  a:\n    steps:\n      - *one\n",
        ] {
            assert!(document(other).is_err(), "{other}");
        }
    }
}
