// SPDX-License-Identifier: Apache-2.0
//! A start of a session: where it keeps its file, a second start at its key, and an act's id.
use serde_json::Value;

#[cfg(unix)]
use super::mode;
use super::{Failed, KEY, Place, TOKEN, answered};
use munus_cli::SystemRandom;

/// A start keeps its session where only its user reads it, and never the token.
///
/// Scenario: a place whose `MUNUS_KEY` names `cy`, which no session is kept at; `munus register
/// --data data` run there, its plane answering the take with `hold-1`.
///
/// Expected behavior:
/// - the line says the session started: the key `cy`, the seat `agent/cy`, the principal `cy`,
///   `hold-1`, the server `http://127.0.0.1:7117` and the space `dev`;
/// - the state directory and its `sessions` are `0700`, the file `cy.json` and its lock `0600`,
///   and no draft is left beside it;
/// - the file holds the session with no turn named and no unsure act, its nonce 16 hexadecimal
///   digits, and neither the line nor the file holds the token.
#[test]
fn a_start_keeps_its_session_owner_only_and_never_the_token() -> Result<(), Failed> {
    let place = Place::new("start")?;
    let tree = place.tree(&[("MUNUS_KEY", Some("cy"))])?;

    let line = answered(&tree, &["register", "--data", "data"])?;

    assert_eq!(
        line["result"]["register"],
        serde_json::json!({
            "key": "cy", "seat": "agent/cy", "principal": "cy", "hold": "hold-1",
            "server": "http://127.0.0.1:7117", "space": "dev"
        })
    );
    let sessions = place.state().join("sessions");
    #[cfg(unix)]
    assert_eq!(
        [
            mode(&place.state())?,
            mode(&sessions)?,
            mode(&sessions.join("cy.json"))?,
            mode(&sessions.join("cy.lock"))?
        ],
        [0o700, 0o700, 0o600, 0o600]
    );
    let names: Vec<String> = std::fs::read_dir(&sessions)?
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<Result<_, _>>()?;
    assert!(
        names.iter().all(|name| !name.contains("draft")),
        "{names:?}"
    );
    let kept = place.kept("cy")?.ok_or("a session at `cy`")?;
    assert_eq!(
        (
            kept.hold.as_str(),
            kept.count,
            kept.unsure.len(),
            kept.nonce.len()
        ),
        ("hold-1", 0, 0, 16)
    );
    assert!(kept.nonce.chars().all(|digit| digit.is_ascii_hexdigit()));
    let file = std::fs::read_to_string(sessions.join("cy.json"))?;
    assert!(!file.contains(TOKEN) && !line.to_string().contains(TOKEN));
    Ok(())
}

/// A second start at a key takes the seat anew, which fences the first, and repoints the session
/// to the hold it began.
///
/// Scenario: in a place, `munus register --data data` run twice at the key `ana`, the plane
/// answering the first take with `hold-1` and the second with `hold-2`.
///
/// Expected behavior:
/// - the plane was given two takes, each of the seat `agent/ana` made as that seat and naming no
///   incarnation, each under an id of its own;
/// - the session's file holds `hold-2`, and a new nonce.
#[test]
fn a_second_start_at_a_key_repoints_its_seat() -> Result<(), Failed> {
    let place = Place::new("again")?;
    let tree = place.tree(&[])?;

    answered(&tree, &["register", "--data", "data"])?;
    let first = place.kept(KEY)?.ok_or("a session at `ana`")?;
    answered(&tree, &["register", "--data", "data"])?;

    let given: Vec<Value> = (place.plane.given().iter())
        .map(|act| serde_json::from_str(act))
        .collect::<Result<_, _>>()?;
    assert_eq!(given.len(), 2);
    for act in &given {
        assert_eq!(
            (&act["act"], &act["as"], &act["declared"]),
            (
                &Value::from("take"),
                &serde_json::json!({ "seat": "agent/ana" }),
                &serde_json::json!(["agent/ana"])
            )
        );
    }
    assert_ne!(given[0]["id"], given[1]["id"]);
    let second = place.kept(KEY)?.ok_or("a session at `ana`")?;
    assert_eq!(
        (first.hold.as_str(), second.hold.as_str()),
        ("hold-1", "hold-2")
    );
    assert_ne!(first.nonce, second.nonce);
    Ok(())
}

/// An act's id is 128 random bits, as 32 lower-case hexadecimal digits, from the source the token
/// is drawn from.
///
/// Scenario: two ids drawn from the system's source.
///
/// Expected behavior:
/// - each is 32 lower-case hexadecimal digits;
/// - the two differ.
#[test]
fn an_act_s_id_is_128_random_bits_as_32_hexadecimal_digits() -> Result<(), Failed> {
    let ids = [
        munus_cli::act_id(&SystemRandom)?,
        munus_cli::act_id(&SystemRandom)?,
    ];

    for id in &ids {
        assert_eq!(id.as_str().len(), 32);
        assert!(
            id.as_str()
                .chars()
                .all(|digit| digit.is_ascii_digit() || ('a'..='f').contains(&digit))
        );
    }
    assert_ne!(ids[0], ids[1]);
    Ok(())
}
