// SPDX-License-Identifier: Apache-2.0
//! The floors as the kit reads them: the names a floor's file holds; which vectors the first
//! rung's slice holds; and the first rung's part of a floor, by vector and by scenario.

use std::collections::BTreeSet;

use munus_kit::floor::{self, Floor, Slice, Unread};

/// A vector recorded from `scenario` whose steps after its head are `steps`, each a JSON object.
fn vector(scenario: &str, steps: &[&str]) -> String {
    let mut text = format!("{{\"vector\":\"v\",\"scenario\":\"{scenario}\",\"settings\":{{}}}}\n");
    for step in steps {
        text.push_str(step);
        text.push('\n');
    }
    text
}

/// The steps of a vector of the first rung: a role declared, two registrations, a send, a take
/// and an answer, the clock and the courier.
const RUNG: [&str; 8] = [
    r#"{"step":1,"do":"act","act":"rule","declares":"role","name":"agent"}"#,
    r#"{"step":2,"do":"act","act":"take","by":"ana"}"#,
    r#"{"step":3,"do":"act","act":"take","by":"bo"}"#,
    r#"{"step":4,"do":"act","act":"send","to":"agent/bo","content":"x","deadline":5}"#,
    r#"{"step":5,"do":"signal","signal":"pull","by":"bo"}"#,
    r#"{"step":6,"do":"act","act":"answer","by":"bo"}"#,
    r#"{"step":7,"do":"time","advance":10}"#,
    r#"{"step":8,"do":"courier"}"#,
];

/// A floor's file names each line that is neither blank nor a comment.
///
/// Scenario: a floor's file of two comment lines, a blank line and three names, one of them
/// indented.
///
/// Expected behavior:
/// - it lists the three names, trimmed, and counts three.
#[test]
fn a_floor_s_file_names_each_line_that_is_neither_blank_nor_a_comment() {
    let text = "# a comment\n# another\n\nalpha\n  beta\ngamma\n";

    assert_eq!(
        floor::listed(text),
        BTreeSet::from(["alpha", "beta", "gamma"])
    );
    assert_eq!(floor::names(text), 3);
}

/// A vector whose every step is one the first rung's journeys make is in the slice, under its
/// scenario.
///
/// Scenario: a vector of a role declared, two registrations, a send to one seat with a deadline,
/// a pull, an answer, the clock and the courier, and the same with a limit declared.
///
/// Expected behavior:
/// - each is in the slice, under the scenario its head names.
#[test]
fn a_vector_of_the_first_rung_s_steps_is_in_the_slice_under_its_scenario() {
    let limit = r#"{"step":9,"do":"act","act":"rule","declares":"limit","lines":{"unattended":1}}"#;
    let with_limit: Vec<&str> = RUNG.iter().copied().chain([limit]).collect();

    assert_eq!(
        floor::first_rung(&vector("tests/a.py::one", &RUNG)).unwrap(),
        Some("tests/a.py::one".to_owned())
    );
    assert_eq!(
        floor::first_rung(&vector("tests/a.py::two", &with_limit)).unwrap(),
        Some("tests/a.py::two".to_owned())
    );
}

/// What a step expects is never read as one of its inputs.
///
/// Scenario: the first rung's vector whose send expects entries that name a field of a wider
/// send and another act; and the same send stating that field as an input.
///
/// Expected behavior:
/// - the vector whose send only expects them is in the slice;
/// - the vector whose send states the field is out of it.
#[test]
fn what_a_step_expects_is_never_read_as_one_of_its_inputs() {
    let expects = r#"{"step":9,"do":"act","act":"send","to":"agent/bo","content":"y","expect":{"entries":[{"act":"ask","copies":2}]}}"#;
    let states = r#"{"step":9,"do":"act","act":"send","to":"agent/bo","content":"y","copies":2,"expect":{"entries":[]}}"#;
    let with = |step| -> Vec<&str> { RUNG.iter().copied().chain([step]).collect() };

    assert_eq!(
        floor::first_rung(&vector("tests/a.py::one", &with(expects))).unwrap(),
        Some("tests/a.py::one".to_owned())
    );
    assert_eq!(
        floor::first_rung(&vector("tests/a.py::one", &with(states))).unwrap(),
        None
    );
}

/// A vector with one step the first rung's journeys do not make is out of the slice.
///
/// Scenario: the first rung's vector with one more step, each alone: a judged kind declared, an
/// ask, a witness, a grant, a backup, a signal of another word, a send to several seats, and a
/// send with each field of a wider send, each named here and not read from the rule's own list,
/// so that a field the rule drops is a case that fails: copies, a line, a gate, a budget, a plan,
/// a grant, a capacity, an expiry, an asserted value, a synopsis, a rest, a default, a kind, and
/// declared fields.
///
/// Expected behavior:
/// - each is out of the slice.
#[test]
fn a_vector_with_a_step_the_first_rung_does_not_make_is_out_of_the_slice() {
    let fields = [
        "copies", "line", "gate", "budget", "plan", "grant", "capacity", "expires", "asserted",
        "synopsis", "rest", "default", "kind", "fields",
    ];
    let wider: Vec<String> = fields
        .iter()
        .map(|field| {
            format!(
                r#"{{"step":9,"do":"act","act":"send","to":"agent/bo","content":"y","{field}":1}}"#
            )
        })
        .collect();
    let others = [
        r#"{"step":9,"do":"act","act":"rule","declares":"judged kind","name":"k"}"#,
        r#"{"step":9,"do":"act","act":"ask","by":"ana"}"#,
        r#"{"step":9,"do":"act","act":"witness","by":"owner"}"#,
        r#"{"step":9,"do":"act","act":"grant","by":"owner"}"#,
        r#"{"step":9,"do":"backup"}"#,
        r#"{"step":9,"do":"signal","signal":"wait","by":"ana"}"#,
        r#"{"step":9,"do":"act","act":"send","to":["agent/bo","agent/cy"],"content":"y"}"#,
    ];

    for step in others
        .iter()
        .copied()
        .chain(wider.iter().map(String::as_str))
    {
        let steps: Vec<&str> = RUNG.iter().copied().chain([step]).collect();
        assert_eq!(
            floor::first_rung(&vector("tests/a.py::one", &steps)).unwrap(),
            None,
            "{step}"
        );
    }
}

/// The first rung's part of a floor counts the vectors of the slice that the floor names, and
/// the scenarios whose every vector of the slice it names.
///
/// Scenario: four vectors: two of one scenario in the slice, one passing; one of another in the
/// slice, passing; and one out of the slice, passing. The floor names the three that pass.
///
/// Expected behavior:
/// - the slice holds three vectors, two of which pass;
/// - it holds two scenarios, one of which passes: the scenario with a vector that does not pass
///   does not.
#[test]
fn the_first_rung_s_part_counts_vectors_and_scenarios_whose_every_vector_passes() {
    let out: Vec<&str> = RUNG
        .iter()
        .copied()
        .chain([r#"{"step":9,"do":"act","act":"ask","by":"ana"}"#])
        .collect();
    let vectors = [
        ("one-a", vector("tests/a.py::one", &RUNG)),
        ("one-b", vector("tests/a.py::one", &RUNG)),
        ("two", vector("tests/a.py::two", &RUNG)),
        ("out", vector("tests/a.py::out", &out)),
    ];
    let passed = BTreeSet::from(["one-a", "two", "out"]);

    let slice = floor::slice(
        vectors.iter().map(|(name, text)| (*name, text.as_str())),
        &passed,
    )
    .unwrap();

    assert_eq!(
        slice,
        Slice {
            vectors: Floor { passed: 2, of: 3 },
            scenarios: Floor { passed: 1, of: 2 },
        }
    );
}

/// The first rung's part tallied over vectors judged one at a time is the slice over the same
/// vectors, so a caller may judge many at once and count them after.
///
/// Scenario: the four vectors of the test before, in two scenarios and out of the slice, each
/// judged by itself, then tallied, in the reverse of their order, against the floor that names
/// three of them.
///
/// Expected behavior:
/// - the tally is the slice over the four in their order: three vectors in the slice, two
///   passing, and two scenarios, one passing.
#[test]
fn a_tally_of_vectors_judged_one_at_a_time_is_their_slice() {
    let out: Vec<&str> = RUNG
        .iter()
        .copied()
        .chain([r#"{"step":9,"do":"act","act":"ask","by":"ana"}"#])
        .collect();
    let vectors = [
        ("one-a", vector("tests/a.py::one", &RUNG)),
        ("one-b", vector("tests/a.py::one", &RUNG)),
        ("two", vector("tests/a.py::two", &RUNG)),
        ("out", vector("tests/a.py::out", &out)),
    ];
    let passed = BTreeSet::from(["one-a", "two", "out"]);
    let judged: Vec<(&str, Option<String>)> = (vectors.iter().rev())
        .map(|(name, text)| (*name, floor::first_rung(text).unwrap()))
        .collect();

    let tally = floor::tally(judged, &passed);

    let slice = floor::slice(
        vectors.iter().map(|(name, text)| (*name, text.as_str())),
        &passed,
    );
    assert_eq!(
        tally,
        Slice {
            vectors: Floor { passed: 2, of: 3 },
            scenarios: Floor { passed: 1, of: 2 },
        }
    );
    assert_eq!(slice.map_err(|unread| format!("{unread:?}")), Ok(tally));
}

/// A vector whose line is not JSON is a failure to read, never counted in or out.
///
/// Scenario: a vector whose second line is not JSON.
///
/// Expected behavior:
/// - reading whether it is in the slice fails, as not JSON.
#[test]
fn a_vector_that_is_not_json_fails_to_read() {
    assert!(matches!(
        floor::first_rung(&vector("tests/a.py::one", &["not json"])),
        Err(Unread::NotJson(_))
    ));
}

/// A vector whose head names no scenario is a failure to read, never counted in or out, and so
/// is one with no head.
///
/// Scenario: the first rung's vector under a head that names no scenario; the same with one more
/// step the first rung does not make, an ask; and a vector of no line at all.
///
/// Expected behavior:
/// - reading whether each is in the slice fails, as naming no scenario;
/// - the slice over the first fails the same way.
#[test]
fn a_vector_whose_head_names_no_scenario_fails_to_read() {
    let headless = |steps: &[&str]| vector("x", steps).replacen(r#""scenario":"x","#, "", 1);
    let with_ask: Vec<&str> = (RUNG.iter().copied())
        .chain([r#"{"step":9,"do":"act","act":"ask","by":"ana"}"#])
        .collect();
    let rung = headless(&RUNG);

    for text in [rung.as_str(), &headless(&with_ask), ""] {
        assert!(
            matches!(floor::first_rung(text), Err(Unread::NoScenario)),
            "{text}"
        );
    }
    assert!(matches!(
        floor::slice([("v", rung.as_str())], &BTreeSet::from(["v"])),
        Err(Unread::NoScenario)
    ));
}
