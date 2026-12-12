// SPDX-License-Identifier: Apache-2.0
//! The reasons a leaf gives about its session: each refusal written as a line and read back byte
//! for byte, with its code's exit class and its one declared key; and the registry before them,
//! read by a client written against it.

use munus_wire::{NextAction, Outcome, Output, Refusal, Text};
use serde_json::{Map, Value, json};

use crate::{derived, registry};

/// The names of the reasons a leaf gives about its session.
const SESSION_S: [&str; 5] = [
    "no_session",
    "not_running",
    "unsure",
    "token_unreadable",
    "key_unusable",
];

/// Each reason a leaf gives about its session is written as a line and read back byte for byte,
/// its code's exit class and its declared key carried.
///
/// Scenario: a send refused for each of the five, the session's key `worktree-a`, its address
/// `http://127.0.0.1:7117`, the act's id, the token's path `/srv/munus/token` and the unusable key
/// `worktree-b` each given, with the next action `munus again <id>` for the act left unsure; each
/// written as a line, read back, and written again.
///
/// Expected behavior:
/// - each line reads back as the output it was written from, and is written again byte for byte;
/// - the exit classes are 3 for `no_session`, 1 for `not_running`, 7 for `unsure`, 1 for
///   `token_unreadable` and 1 for `key_unusable`;
/// - the details carry `key`, `server`, `id`, `path` and `key`, each the value given, and nothing
///   else.
#[test]
fn each_reason_of_a_session_is_written_as_a_line_and_read_back_byte_for_byte() {
    let text = |text: &str| Text::new(text).unwrap();
    let id = "0123456789abcdef0123456789abcdef";
    let again = NextAction::new(
        text(&format!("munus again {id}")),
        text("Send the same act again under its id"),
    );
    let refused = [
        (Refusal::no_session(&text("worktree-a")), Vec::new()),
        (
            Refusal::not_running(&text("http://127.0.0.1:7117")),
            Vec::new(),
        ),
        (Refusal::unsure(&text(id)), vec![again]),
        (
            Refusal::token_unreadable(&text("/srv/munus/token")),
            Vec::new(),
        ),
        (Refusal::key_unusable(&text("worktree-b")), Vec::new()),
    ];
    let args: Map<String, Value> = json!({ "to": "agent/bo" }).as_object().unwrap().clone();

    let mut read_back = Vec::new();
    for (refusal, next) in refused {
        let outcome = Outcome::Refusal {
            args: Some(args.clone()),
            refusal,
        };
        let output = Output::new(text("send"), outcome, next).unwrap();
        let line = output.line().unwrap();
        let read: Output = serde_json::from_str(&line).unwrap();
        assert_eq!((&read, read.line().unwrap()), (&output, line.clone()));
        let details = serde_json::from_str::<Value>(&line).unwrap()["error"]["details"].clone();
        read_back.push((read.exit_class().number(), details));
    }

    assert_eq!(
        read_back,
        [
            (3, json!({ "key": "worktree-a" })),
            (1, json!({ "server": "http://127.0.0.1:7117" })),
            (7, json!({ "id": id })),
            (1, json!({ "path": "/srv/munus/token" })),
            (1, json!({ "key": "worktree-b" })),
        ]
    );
}

/// A client written against the registry before the reasons of a session reads the registry
/// with them: they only add, each once, under codes it knows.
///
/// Scenario: the registry as data, and the same registry with the five reasons a leaf gives
/// about its session taken out, as a client written before them knows it.
///
/// Expected behavior:
/// - the registry holds the five, each once, and five reasons more than the one before them;
/// - the registry's compatibility test finds no break from the one before them to it.
#[test]
fn a_client_written_before_the_reasons_of_a_session_reads_the_registry() {
    let registry_now = derived::registry();
    let mut before = registry_now.clone();
    before["reasons"]
        .as_array_mut()
        .unwrap()
        .retain(|reason| !SESSION_S.contains(&reason["name"].as_str().unwrap()));

    let breaks = registry::registry_breaks(&before, &registry_now);

    let names: Vec<&str> = (registry_now["reasons"].as_array().unwrap().iter())
        .filter_map(|reason| reason["name"].as_str())
        .filter(|name| SESSION_S.contains(name))
        .collect();
    assert_eq!(names, SESSION_S);
    let count = |registry: &Value| registry["reasons"].as_array().unwrap().len();
    assert_eq!(count(&registry_now), count(&before) + 5);
    assert!(breaks.is_empty(), "{breaks:#?}");
}
