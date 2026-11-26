// SPDX-License-Identifier: Apache-2.0
//! What the floor of the stage `replay` compares of two vectors, their steps, and its rule over
//! the sides of a change, judged with no machine: which vectors hold the same steps, and which of
//! them the floor must name.

use std::collections::{BTreeMap, BTreeSet};

use xtask::stages::replay::judged::{self, Sides};
use xtask::stages::replay::steps::{self, Recorded};

use super::floor::vector;

/// The head of a vector named `name` from the test `scenario`, with `settings`, and its one step.
fn text(name: &str, scenario: &str, settings: &str, step: &str) -> String {
    format!(
        "{{\"vector\":\"{name}\",\"scenario\":\"{scenario}\",\"settings\":{settings}}}\n{step}\n"
    )
}

/// The step every vector of the table below starts from.
const STEP: &str =
    "{\"step\":1,\"do\":\"time\",\"advance\":10,\"expect\":{\"outcome\":\"ok\",\"entries\":[]}}";

/// Two vectors hold the same steps when only their names, their tests, the order of their keys
/// or the way a number is written differ, and different steps when anything else does.
///
/// Scenario: a vector `a` from the test `tests/test_t.py::test_t[one]`, with the setting `rate`
/// at `null`, whose one step advances the clock 10 seconds; and a table of others: the same
/// under another name and from another test; with the keys of its step in another order; with
/// `10` written `10.0` and `1e1`; with the setting `rate` absent; with the setting at `[1, 60]`;
/// with the step numbered 2; with an advance of 10.5; with another expected outcome; and a text
/// that is not JSON. What varies is the other vector.
///
/// Expected behavior:
/// - the first four hold the same steps as `a`;
/// - each of the next five holds other steps;
/// - the text that is not JSON holds none.
#[test]
fn two_vectors_hold_the_same_steps_when_only_their_names_tests_key_order_or_number_forms_differ() {
    let base =
        |settings: &str, step: &str| text("a", "tests/test_t.py::test_t[one]", settings, step);
    let a = steps::recorded(&base("{\"rate\":null}", STEP)).steps;
    let same = [
        text("b", "tests/test_u.py::test_u", "{\"rate\":null}", STEP),
        base(
            "{\"rate\":null}",
            "{\"expect\":{\"entries\":[],\"outcome\":\"ok\"},\"advance\":10,\"do\":\"time\",\"step\":1}",
        ),
        base("{\"rate\":null}", &STEP.replace("10", "10.0")),
        base("{\"rate\":null}", &STEP.replace("10", "1e1")),
    ];
    let other = [
        base("{}", STEP),
        base("{\"rate\":[1,60]}", STEP),
        base("{\"rate\":null}", &STEP.replace("\"step\":1", "\"step\":2")),
        base("{\"rate\":null}", &STEP.replace("10", "10.5")),
        base("{\"rate\":null}", &STEP.replace("\"ok\"", "\"refused\"")),
    ];

    assert!(a.is_some());
    for vector in same {
        assert_eq!(steps::recorded(&vector).steps, a, "{vector}");
    }
    for vector in other {
        assert_ne!(steps::recorded(&vector).steps, a, "{vector}");
    }
    assert_eq!(steps::recorded("{\"vector\":\"a\"\n").steps, None);
}

/// A vector's test is named as a `Test-Change` trailer names it, with its parameters.
///
/// Scenario: two vectors, one from `tests/test_rows.py::test_every_row[edit]` and one whose head
/// names no test.
///
/// Expected behavior:
/// - the first's test is `models/reference/tests/test_rows.py::test_every_row[edit]`;
/// - the second has none.
#[test]
fn a_vector_s_test_is_named_as_a_trailer_names_it_with_its_parameters() {
    assert_eq!(
        steps::recorded(&vector("a", "take")).test.as_deref(),
        Some("models/reference/tests/test_rows.py::test_every_row[edit]")
    );
    assert_eq!(
        steps::recorded("{\"vector\":\"a\",\"settings\":{}}\n").test,
        None
    );
}

/// The names `names`, as a set.
fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// What each vector `(name, act)` records, by name.
fn kit(vectors: &[(&str, &str)]) -> BTreeMap<String, Recorded> {
    vectors
        .iter()
        .map(|(name, act)| ((*name).to_owned(), steps::recorded(&vector(name, act))))
        .collect()
}

/// A pass held by twins needs one of them named: a finding names every twin where none is, and
/// a named twin holds it wherever it sorts.
///
/// Scenario: against a base whose floor named `x`, deleted by the change, a table of kits now in
/// which `w` and `y` both hold the steps of `x`: the floor naming neither; the floor naming
/// `y`, which sorts after `w`; and the floor naming both. What varies is the floor now.
///
/// Expected behavior:
/// - with neither named, one finding, whole, that names `w` and `y` and asks for one of them;
/// - with `y` named, no finding, and the note that `y` holds the steps of `x`;
/// - with both named, no finding, and the note that `w` and `y` hold them.
#[test]
fn a_pass_held_by_twins_needs_one_of_them_named_wherever_it_sorts() {
    let floor_then = set(&["x"]);
    let changed = set(&["x"]);
    let then = kit(&[("x", "take")]);
    let now = kit(&[("w", "take"), ("y", "take")]);
    let judge = |floor_now: &BTreeSet<String>| {
        judged::judge(
            &Sides {
                floor_then: &floor_then,
                floor_now,
                changed: &changed,
                then: &then,
                now: &now,
            },
            &[],
        )
    };

    let neither = judge(&set(&[]));
    let second = judge(&set(&["y"]));
    let both = judge(&set(&["w", "y"]));

    assert_eq!(
        neither
            .findings
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        [
            "[replay] spec/passed.txt:1: The vector `x` was named at the base, and its steps are now recorded as `w` and `y`, which the file does not name. — fix: Name one of them in the file, and mend the kernel where it does not pass: a vector that passed stays passed, under whatever name it is recorded."
        ]
    );
    assert_eq!(second.findings, []);
    assert_eq!(
        second.notes,
        ["`x` left `spec/passed.txt`, and `y`, which it names, holds its steps."]
    );
    assert_eq!(both.findings, []);
    assert_eq!(
        both.notes,
        ["`x` left `spec/passed.txt`, and `w` and `y`, which it names, hold its steps."]
    );
}

/// A vector recorded again in place is judged moved in only by the vectors the change modifies
/// or deletes, never by one it leaves as it was.
///
/// Scenario: against a base whose floor named `u` and `x`, a change that records `x` again in
/// its place with the steps that `u`, unchanged, holds; the floor still names both.
///
/// Expected behavior:
/// - no finding, and the one note that `x`, recorded again in its place, is held to its new
///   steps.
#[test]
fn a_vector_recorded_again_in_place_is_judged_moved_in_only_by_the_vectors_the_change_touches() {
    let judged = judged::judge(
        &Sides {
            floor_then: &set(&["u", "x"]),
            floor_now: &set(&["u", "x"]),
            changed: &set(&["x"]),
            then: &kit(&[("x", "take")]),
            now: &kit(&[("u", "send"), ("x", "send")]),
        },
        &[],
    );

    assert_eq!(judged.findings, []);
    assert_eq!(
        judged.notes,
        [
            "`x` was recorded again in its place with other steps, and `spec/passed.txt` names it, so it is held to those steps."
        ]
    );
}

/// A name recorded again in its place with other steps is noted where a named twin still holds
/// the steps it had, and not where its own steps are the same.
///
/// Scenario: against a base whose floor named `u` and `x`, twins that both held a take then a
/// send, a table of two changes to `x` alone, the floor still naming both: `x` cut short to the
/// take; and `x` recorded again with the same steps. What varies is the change.
///
/// Expected behavior:
/// - cut short, no finding, and the one note that `x`, recorded again in its place, is held to
///   its new steps, though `u` still holds the steps it had;
/// - with the same steps, no finding and no note.
#[test]
fn a_name_recorded_again_in_place_is_noted_where_a_named_twin_still_holds_the_steps_it_had() {
    let judge = |act: &str| {
        judged::judge(
            &Sides {
                floor_then: &set(&["u", "x"]),
                floor_now: &set(&["u", "x"]),
                changed: &set(&["x"]),
                then: &kit(&[("x", "take+send")]),
                now: &kit(&[("u", "take+send"), ("x", act)]),
            },
            &[],
        )
    };

    let cut = judge("take");
    let same = judge("take+send");

    assert_eq!(cut.findings, []);
    assert_eq!(
        cut.notes,
        [
            "`x` was recorded again in its place with other steps, and `spec/passed.txt` names it, so it is held to those steps."
        ]
    );
    assert_eq!(same, judged::Judged::default());
}
