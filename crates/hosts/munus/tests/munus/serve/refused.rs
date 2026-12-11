// SPDX-License-Identifier: Apache-2.0
//! Starts of the built program that a data directory refuses, each printing its one refusal and
//! serving nothing: a directory whose kept time is ahead of the system's clock, started on that
//! clock, `data_unusable`; and a directory whose anchor holds the space and whose ledger is gone,
//! `store_unopened`.

use std::path::Path;

use kernel::shape::ledger::{Name, Space};

use super::held::moved;
use super::missing;
use super::running::{RULE, Running, act, dev};

/// Returns how a start of the program on `data` ended: its exit code, its one line on standard
/// output read as JSON, and its standard error; or panics where it serves.
fn refused(data: &Path) -> (Option<i32>, serde_json::Value, String) {
    let mut start = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    let status = start.ended();
    let printed = start.out_once(|_| false);
    assert_eq!(printed.lines().count(), 1, "{printed}");
    let refusal = serde_json::from_str(&printed).unwrap();
    (
        status.and_then(|status| status.code()),
        refusal,
        start.err(),
    )
}

/// Returns whether the anchor that `data` keeps holds a generation of the space `dev`, which a
/// start gives it before its ready line.
fn anchors_dev(data: &Path) -> bool {
    let bytes = std::fs::read(data.join("anchor")).unwrap();
    store::kept::anchor::read(&bytes).is_ok_and(|held| {
        held.generations
            .contains_key(&Space(Name("dev".to_owned())))
    })
}

/// A start on the system's clock of a directory whose kept time is ahead of that clock is
/// refused, its note saying why and the change, since its time would stand still there.
///
/// Scenario: the built program on a directory of the test's own with `--clock held`; the owner
/// declares `agent`, and the clock is moved a hundred thousand seconds on. The program is
/// killed, and started again on the directory with no `--clock`, the system's.
///
/// Expected behavior:
/// - the move is answered 200;
/// - the second start prints one line, the refusal `data_unusable` of `serve`, and exits `1`;
/// - its standard error is, asserted whole, the one note that it did not start, since the
///   directory keeps a time ahead of the system's clock, with the change: `--clock held`, or
///   another directory.
#[test]
fn a_start_on_the_system_s_clock_of_a_directory_ahead_of_it_is_refused() {
    let data = missing("munus-ahead");
    let words = [
        "--port",
        "0",
        "--clock",
        "held",
        "--data",
        data.to_str().unwrap(),
    ];
    let mut held = Running::start(&words);
    held.client("owner").act(&dev(), &act(RULE)).unwrap();
    let now = moved(&held, 0).1.unwrap();
    let on = moved(&held, now + 100_000).0;
    held.killed();

    let (code, refusal, err) = refused(&data);

    assert_eq!(on, 200);
    assert_eq!(
        (
            &refusal["ok"],
            &refusal["command"],
            &refusal["error"]["reason"]
        ),
        (&false.into(), &"serve".into(), &"data_unusable".into())
    );
    assert_eq!(code, Some(1));
    assert_eq!(
        err,
        "note: `munus serve` did not start: the data directory keeps a time ahead of this system's clock, and on that clock its time would stand still until the clock caught up: serve it with `--clock held`, or name another directory with `--data`.\n"
    );
}

/// A start beside an anchor that holds the space, where the ledger is gone, is refused and
/// makes no ledger, so that an empty ledger is never served in place of the one that was lost.
///
/// Scenario: the built program on a directory of the test's own, where the owner declares
/// `agent`; the program is killed, the ledger and the files SQLite keeps beside it are removed,
/// and the program is started again on the directory.
///
/// Expected behavior:
/// - before the kill, the anchor holds the space `dev`;
/// - the start prints one line, the refusal `store_unopened` of `serve`, and exits `1`;
/// - its fix, asserted whole, names another directory and leaves this one as it is;
/// - its standard error is, asserted whole, the one note that it did not start, since the
///   directory holds a store or an anchor the start cannot open, or one without the other, with
///   the change;
/// - no ledger is there after it.
#[test]
fn a_start_beside_an_anchor_that_holds_the_space_with_no_ledger_is_refused() {
    let data = missing("munus-ledger-lost");
    let mut first = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    first.client("owner").act(&dev(), &act(RULE)).unwrap();
    let anchored = anchors_dev(&data);
    first.killed();
    for file in ["ledger", "ledger-wal", "ledger-shm"] {
        let path = data.join(file);
        if path.exists() {
            std::fs::remove_file(path).unwrap();
        }
    }

    let (code, refusal, err) = refused(&data);

    assert!(anchored);
    assert_eq!(
        (
            &refusal["ok"],
            &refusal["command"],
            &refusal["error"]["reason"]
        ),
        (&false.into(), &"serve".into(), &"store_unopened".into())
    );
    assert_eq!(code, Some(1));
    assert_eq!(
        refusal["fix"],
        "Start again with `--data` naming another directory, or a path where nothing is, which the start makes; leave this one as it is, since it may keep what was served."
    );
    assert_eq!(
        err,
        "note: `munus serve` did not start: the data directory holds a store or an anchor that this start cannot open, or one without the other: name another directory with `--data`.\n"
    );
    assert!(!data.join("ledger").exists());
}
