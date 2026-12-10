// SPDX-License-Identifier: Apache-2.0
//! The forms of what an act states that the plane reads, `fixtures/act/forms.json`, which every language reads: for each act, its form in words, examples of it, and examples of forms the plane does not read, each with `because`.
//!
//! Every example, of a form the plane reads or not, is an act that this crate
//! reads, since the wire carries any `declared`: which form the plane reads is
//! its own, and the description of `declared` says it.

use munus_wire::{Act, Natural, Open};
use serde::Deserialize;
use serde_json::Value;

const ACT_FORMS: &str = include_str!("../../fixtures/act/forms.json");

/// The form of one act's `declared`: its word, the form in words, its examples, and those of forms the plane does not read.
#[derive(Deserialize)]
struct ActForm {
    act: String,
    form: String,
    valid: Vec<String>,
    invalid: Vec<Unread>,
}

/// An example of a form the plane does not read, and why.
#[derive(Deserialize)]
struct Unread {
    example: String,
    because: String,
}

/// Returns the word of the act `line` carries, where it is read and written back byte for byte.
fn word(line: &str) -> Option<String> {
    let act: Act = serde_json::from_str(line).ok()?;
    let written = serde_json::to_string(&act).ok()?;
    match (written == line, &act.act) {
        (true, Open::Known(word)) => serde_json::to_value(word).ok()?.as_str().map(str::to_owned),
        (true, Open::Unknown(_)) | (false, _) => None,
    }
}

/// Says whether `declared` is in the forms every act shares: its values, each a text, then its
/// pairs, each a name and its value, in the order of the names and each name once; a fact named
/// by its kind and its id, as a text; a time as a whole number in a string.
fn in_the_shared_forms(declared: &[Value]) -> bool {
    let first_pair = (declared.iter())
        .position(Value::is_array)
        .unwrap_or(declared.len());
    let (values, pairs) = declared.split_at(first_pair);
    let named: Option<Vec<&str>> = pairs.iter().map(held).collect();
    values.iter().all(Value::is_string)
        && named.is_some_and(|names| names.is_sorted_by(|before, after| before < after))
}

/// Returns the name of `pair`, where it is a list of a name and a value in its name's form: a
/// fact's id, under `task` or `hold`, a text; a time, under `deadline`, a whole number in a string.
fn held(pair: &Value) -> Option<&str> {
    let [Value::String(name), value] = pair.as_array()?.as_slice() else {
        return None;
    };
    let in_form = match name.as_str() {
        "task" | "hold" => value.is_string(),
        "deadline" => serde_json::from_value::<Natural>(value.clone()).is_ok(),
        _ => true,
    };
    in_form.then_some(name.as_str())
}

/// Every example of an act's form, read or not by the plane, is an act the wire reads and writes
/// back byte for byte, of the act it is a form of.
///
/// Scenario: the forms that every language reads, one for each act the plane reads from the wire
/// (§7), each with its form in words, examples of it, and examples of forms the plane does not
/// read, each with `because`.
///
/// Expected behavior:
/// - the forms are of nine acts, in order: `rule`, `take`, `send`, `answer`, `attend`, `cancel`,
///   `release`, `report` and `refuse`;
/// - each states its form in words, and has an example of it and one of a form the plane does not
///   read;
/// - every example is read, and written back by the JSON library byte for byte, as an act of the
///   word its form is of;
/// - each `because` ends with a full stop.
#[test]
fn every_example_of_an_act_s_form_is_an_act_the_wire_reads_and_writes_back() {
    let forms: Vec<ActForm> = serde_json::from_str(ACT_FORMS).unwrap();

    let acts: Vec<&str> = forms.iter().map(|form| form.act.as_str()).collect();
    assert_eq!(
        acts,
        [
            "rule", "take", "send", "answer", "attend", "cancel", "release", "report", "refuse"
        ]
    );
    for form in &forms {
        assert!(
            !form.form.is_empty() && !form.valid.is_empty() && !form.invalid.is_empty(),
            "{}",
            form.act
        );
        let examples = (form.valid.iter()).chain(form.invalid.iter().map(|unread| &unread.example));
        for example in examples {
            assert_eq!(
                word(example).as_deref(),
                Some(form.act.as_str()),
                "{example}"
            );
        }
        for unread in &form.invalid {
            assert!(unread.because.ends_with('.'), "{}", unread.example);
        }
    }
}

/// Every example of a form the plane reads states its values, then its pairs in the order of their
/// names, a fact as its kind and its id, and a time as a whole number in a string.
///
/// Scenario: each example of a form the plane reads, of the nine acts of the forms that every
/// language reads (§1.1).
///
/// Expected behavior:
/// - each states each value, a text, before its pairs;
/// - each pair is a list of a name and its value, the names in their order, each once;
/// - the value of a pair `task` or `hold`, a fact named by its kind, is its id as a text;
/// - the value of a pair `deadline`, a time, is a whole number written as a string.
#[test]
fn every_example_of_a_form_the_plane_reads_states_its_values_then_its_pairs_by_name() {
    let forms: Vec<ActForm> = serde_json::from_str(ACT_FORMS).unwrap();
    for form in forms {
        for example in &form.valid {
            let act: Act = serde_json::from_str(example).unwrap();
            assert!(in_the_shared_forms(&act.declared), "{example}");
        }
    }
}
