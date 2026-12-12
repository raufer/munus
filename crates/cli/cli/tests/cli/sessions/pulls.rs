// SPDX-License-Identifier: Apache-2.0
//! A pull: of new work, a read of the seat's `waiting`, a take of each new task, then the pull
//! naming them; its turn, `<nonce>-<count>`, attended and opened anew at its margin; and two
//! sessions whose turns never share a name.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use munus_cli::session::{MARGIN, STATE_DIR, Sessions};
use munus_cli::{SystemPlane, SystemRandom, World};
use serde_json::{Value, json};

use super::acts::scripted;
use super::{Failed, KEY, Place, answered};

/// A pull of new work reads the seat's waiting tasks, takes each, then pulls them into a turn
/// named for the session, and the session's file keeps what it did.
///
/// Scenario: the client's scripted server, which answers a read of a seat with `task-1` and
/// `task-2` waiting, each take with its receipt, and the pull with its turn; a session `ana` at its
/// address, whose nonce is `0123456789abcdef`; `munus pull`.
///
/// Expected behavior:
/// - the server hears, in order, a read, two acts and a signal: the takes of `task-1` and
///   `task-2`, then a pull into the turn `0123456789abcdef-1` naming both;
/// - the session's file keeps the open turn `0123456789abcdef-1` with its first pull, both tasks
///   named and taken, and no act unsure.
#[test]
fn a_pull_of_new_work_reads_takes_then_pulls() -> Result<(), Failed> {
    let place = Place::new("pulls")?;
    let turn = "0123456789abcdef-1";
    let seat =
        json!({ "seat": { "unattended": "2", "gated": "0", "waiting": ["task-1", "task-2"] } });
    let pulled = json!({ "pull": { "turn": turn, "shown": [] } });
    let server = scripted::Scripted::start(vec![
        scripted::Step::Answer(200, seat.to_string()),
        scripted::Step::Receipt,
        scripted::Step::Receipt,
        scripted::Step::Answer(200, pulled.to_string()),
    ]);
    let mut session = place.session(KEY);
    session.server = format!("http://{}", server.address());
    Sessions::at(&place.state())?.write(&session, &SystemRandom)?;
    let state = place.state();
    let tree = munus_cli::tree_in(World::new(
        move |name| match name {
            STATE_DIR => Some(state.clone().into_os_string()),
            "MUNUS_KEY" => Some(KEY.into()),
            _ => None,
        },
        Some(place.root().to_path_buf()),
        SystemRandom,
        SystemPlane::trying(std::num::NonZeroU32::MIN),
    ))?;

    let line = answered(&tree, &["pull"])?;

    assert_eq!(line["result"], pulled, "{line}");
    let heard: Vec<scripted::Heard> = (0..4).map(|_| server.heard()).collect();
    let routes: Vec<&str> = (heard.iter())
        .map(|heard| heard.line.split('/').nth(4).unwrap_or_default())
        .collect();
    assert_eq!(
        routes,
        ["reads HTTP", "acts HTTP", "acts HTTP", "signals HTTP"]
    );
    let bodies: Vec<Value> = (heard.iter())
        .map(|heard| serde_json::from_str(&heard.body))
        .collect::<Result<_, _>>()?;
    assert_eq!(
        (&bodies[1]["declared"], &bodies[2]["declared"]),
        (&json!([["task", "task-1"]]), &json!([["task", "task-2"]]))
    );
    assert_eq!(
        (&bodies[3]["pull"]["turn"], &bodies[3]["pull"]["tasks"]),
        (&json!(turn), &json!(["task-1", "task-2"]))
    );
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    assert_eq!(
        (kept.open.as_deref(), kept.first.is_some(), kept.count),
        (Some(turn), true, 1)
    );
    assert_eq!(
        (&kept.named, &kept.taken),
        (
            &vec!["task-1".to_owned(), "task-2".to_owned()],
            &vec!["task-1".to_owned(), "task-2".to_owned()]
        )
    );
    assert_eq!(kept.unsure.len(), 0);
    Ok(())
}

/// A turn whose first pull is 45 minutes old is attended, and the next pull opens a new turn; a
/// minute short of it, the turn stays open.
///
/// Scenario: in a place whose clock the test holds, `munus pull task-1` at 1000 seconds; again at
/// 1000 + 2699; and again at 1000 + 2700.
///
/// Expected behavior:
/// - the first two pull into the turn `<nonce>-1`, and no act is sent;
/// - the third sends an `attend` of `<nonce>-1` first, then pulls into `<nonce>-2`, whose first
///   pull is 3700.
#[test]
fn a_turn_is_attended_and_a_new_one_opened_at_its_margin() -> Result<(), Failed> {
    let place = Place::new("margin")?;
    let now = Arc::new(AtomicU64::new(1000));
    let state = place.state();
    let clock = Arc::clone(&now);
    let world = World::timed(
        move |name| match name {
            STATE_DIR => Some(state.clone().into_os_string()),
            "MUNUS_KEY" => Some(KEY.into()),
            _ => None,
        },
        Some(place.root().to_path_buf()),
        SystemRandom,
        place.plane_of(),
        move || clock.load(Ordering::SeqCst),
    );
    let tree = munus_cli::tree_in(world)?;
    let nonce = place.session(KEY).nonce;

    let mut turns = Vec::new();
    for at in [1000, 1000 + MARGIN - 1, 1000 + MARGIN] {
        now.store(at, Ordering::SeqCst);
        let line = answered(&tree, &["pull", "task-1"])?;
        turns.push(line["result"]["pull"]["turn"].clone());
        if at < 1000 + MARGIN {
            assert_eq!(place.plane.given(), Vec::<String>::new());
        }
    }

    assert_eq!(
        turns,
        [
            json!(format!("{nonce}-1")),
            json!(format!("{nonce}-1")),
            json!(format!("{nonce}-2"))
        ]
    );
    let attended: Value = serde_json::from_str(place.plane.given().first().ok_or("an attend")?)?;
    assert_eq!(
        (&attended["act"], &attended["declared"]),
        (&json!("attend"), &json!([format!("{nonce}-1")]))
    );
    let kept = place.kept(KEY)?.ok_or("ana's session")?;
    assert_eq!(
        (kept.open, kept.first),
        (Some(format!("{nonce}-2")), Some(1000 + MARGIN))
    );
    Ok(())
}

/// Two sessions' turns never share a name: each is named by its own session's nonce, drawn at its
/// start.
///
/// Scenario: in a place, `munus register --data data` at `cy` and at `dee`, then `munus pull
/// task-1` in each.
///
/// Expected behavior:
/// - each pull's turn is its own session's nonce and `-1`;
/// - the two names differ.
#[test]
fn two_sessions_turns_never_share_a_name() -> Result<(), Failed> {
    let place = Place::new("turns")?;
    let mut names = Vec::new();
    for key in ["cy", "dee"] {
        let tree = place.tree(&[("MUNUS_KEY", Some(key))])?;
        answered(&tree, &["register", "--data", "data"])?;
        let line = answered(&tree, &["pull", "task-1"])?;
        let nonce = place.kept(key)?.ok_or("a session")?.nonce;
        let turn = line["result"]["pull"]["turn"]
            .as_str()
            .ok_or("a turn")?
            .to_owned();
        assert_eq!(turn, format!("{nonce}-1"));
        names.push(turn);
    }

    assert_ne!(names[0], names[1]);
    Ok(())
}
