// SPDX-License-Identifier: Apache-2.0
//! What `serve` prints, against the snapshots kept beside the program's own:
//! a start on a directory whose token is kept, as the program prints it; and
//! each event of a server's log, as the one writer prints it, in both forms.
//! Serving is not built, so the events are written by `cli::log`, the writer
//! that a serving program calls. Then the token that starts of the program
//! keep in one directory, however they race there or are killed.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use cli::serve::{Event, Failure, Ready, Serve, Token, Why};
use cli::{Colour, Form, Streams};

use super::{FORMS, and, files};

/// The token kept in the start's directory, so that the start prints the same bytes on every run.
const KEPT: &str = "dev_0123456789abcdef0123456789abcdef";

/// Returns the folder of the snapshots.
fn snapshots() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/munus/snapshots")
}

/// Returns the snapshots of `case` in `form` that differ from `printed`, by path, or
/// writes them again when `SNAPSHOTS` asks for it.
fn differing(
    case: &str,
    form: &str,
    printed: impl IntoIterator<Item = (&'static str, Vec<u8>)>,
) -> Vec<String> {
    let overwrite = std::env::var("SNAPSHOTS").is_ok_and(|value| value == "overwrite");
    let mut differ = Vec::new();
    for (file, bytes) in printed {
        let path = snapshots().join(format!("{case}.{form}.{file}"));
        if overwrite {
            std::fs::write(&path, &bytes).unwrap();
        } else if std::fs::read(&path).ok().as_ref() != Some(&bytes) {
            differ.push(path.display().to_string());
        }
    }
    differ
}

/// Returns what the program prints for `words` in `folder`, with no variable.
fn munus_in(folder: &Path, words: &[String]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(words)
        .current_dir(folder)
        .env_clear()
        .output()
}

/// Returns a folder of the test's own whose directory `kept`, of the mode `0700`, keeps the token [`KEPT`], with the mode `0600`.
fn kept_folder() -> PathBuf {
    use std::os::unix::fs::OpenOptionsExt as _;

    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("serve-start");
    if folder.exists() {
        std::fs::remove_dir_all(&folder).unwrap();
    }
    std::fs::create_dir_all(folder.join("kept")).unwrap();
    // The start refuses a directory group or others may write, so its mode is set whatever the umask.
    std::fs::set_permissions(
        folder.join("kept"),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(folder.join("kept/token"))
        .unwrap();
    std::io::Write::write_all(&mut file, format!("{KEPT}\n").as_bytes()).unwrap();
    folder
}

/// A start on a directory whose token is kept prints what its snapshots hold, in both forms.
///
/// Scenario: the built program, with no variable, run in a folder of the test's own on the
/// line `serve --data kept --port 0 --clock held --space kit --owner owner`, the line the
/// kit's driver starts with, where the directory `kept` already keeps a token with the mode
/// `0600`. What varies is the form: JSON, or the readable form asked for with `--human`.
///
/// Expected behavior:
/// - the standard output, the standard error and the exit class, in each form, are byte for
///   byte what the snapshots `serve-start.*` hold: no snapshot differs.
#[test]
fn a_start_on_a_kept_directory_prints_what_its_snapshots_hold_in_both_forms() {
    let folder = kept_folder();
    let line = and(
        &[],
        &[
            "serve", "--data", "kept", "--port", "0", "--clock", "held", "--space", "kit",
            "--owner", "owner",
        ],
    );
    let mut differ = Vec::new();
    for (form, asks) in FORMS {
        let printed = munus_in(&folder, &and(&line, asks)).unwrap();
        differ.extend(differing("serve-start", form, files(&printed)));
    }
    assert!(
        differ.is_empty(),
        "These snapshots differ from what the program prints: {differ:#?}. Read the change, then run with `SNAPSHOTS=overwrite` to write them again."
    );
}

/// Returns one event of each member of the sum, for the start of the kit's driver on the
/// directory `kept`, listening on the port 50123 that the system chose.
fn each_event() -> Vec<Event> {
    let token = Token::read(KEPT).unwrap();
    let args = serde_json::from_value(serde_json::json!({
        "data": "kept", "port": 0, "clock": "held", "space": "kit", "owner": "owner"
    }))
    .unwrap();
    let serve = Serve::read(&args, |_| Ok(token.clone())).unwrap();
    vec![
        Event::Ready(Ready::new(&serve, 50_123)),
        Event::CourierFailed {
            space: "kit".to_owned(),
            kind: Failure::Store,
        },
        Event::FollowerFailed {
            space: "kit".to_owned(),
            kind: Failure::Fault,
        },
        Event::Stopped(Why::Interrupted),
    ]
}

/// Each event of a server's log prints what its snapshots hold, in both forms.
///
/// Scenario: one event of each member of the sum, in a server's order: `server.ready` for
/// the start of the kit's driver on the directory `kept`, listening on the port 50123 that
/// the system chose; `courier.failed` for the space `kit`, its store not answering;
/// `follower.failed` for `kit`, on a fault; and `server.stopped`, interrupted. They are
/// written one after another by the one writer, `cli::log`, without colour. What varies is
/// the form: JSON, or the readable form.
///
/// Expected behavior:
/// - the standard output and the standard error, in each form, are byte for byte what the
///   snapshots `serve-events.*` hold: no snapshot differs.
#[test]
fn each_event_of_a_server_s_log_prints_what_its_snapshots_hold_in_both_forms() {
    let mut differ = Vec::new();
    for (name, form) in [("json", Form::Json), ("human", Form::Human)] {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        {
            let mut streams = Streams::new((&mut out, Colour::Off), (&mut err, Colour::Off));
            for event in each_event() {
                cli::log(&event, form, &mut streams).unwrap();
            }
        }
        differ.extend(differing(
            "serve-events",
            name,
            [("stdout", out), ("stderr", err)],
        ));
    }
    assert!(
        differ.is_empty(),
        "These snapshots differ from what the writer prints: {differ:#?}. Read the change, then run with `SNAPSHOTS=overwrite` to write them again."
    );
}

/// Returns a path of the test's own where nothing is.
fn missing(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    if path.exists() {
        std::fs::remove_dir_all(&path).unwrap();
    }
    path
}

/// Returns a start of the program on the directory `data`, with no variable, not yet spawned.
fn start_on(data: &Path) -> Command {
    let mut start = Command::new(env!("CARGO_BIN_EXE_munus"));
    start
        .args(["serve", "--data"])
        .arg(data)
        .env_clear()
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    start
}

/// Returns the exit status of a start and the token it gives, none where it is refused.
fn gave(output: &Output) -> (Option<i32>, Option<String>) {
    let line: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let token = line["result"]["serve"]["token"].as_str().map(str::to_owned);
    (output.status.code(), token)
}

/// Returns what the file `token` of `data` holds but its newline, none where there is none.
fn token_in(data: &Path) -> Option<String> {
    let text = std::fs::read_to_string(data.join("token")).ok()?;
    Some(text.trim_end_matches('\n').to_owned())
}

/// Starts of the program that race on one directory keep one token, and none is refused.
///
/// Scenario: twelve directories of the test's own that do not exist, each given as `--data`
/// to six starts of the built program, spawned one right after the other.
///
/// Expected behavior:
/// - every start exits 0 and gives the token that the directory's file `token` holds.
#[test]
fn starts_of_the_program_that_race_on_one_directory_keep_one_token_and_none_is_refused() {
    for round in 0..12 {
        let data = missing(&format!("serve-race-{round}"));
        let starts: Vec<_> = (0..6).map(|_| start_on(&data).spawn().unwrap()).collect();
        let outputs: Vec<Output> = starts
            .into_iter()
            .map(|start| start.wait_with_output().unwrap())
            .collect();
        let kept = token_in(&data);
        assert!(kept.is_some(), "round {round}");
        for output in &outputs {
            assert_eq!(
                gave(output),
                (Some(0), kept.clone()),
                "round {round}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
}

/// Starts of the program killed at any step leave the token whole or none, and the next start
/// keeps it.
///
/// Scenario: sixteen directories of the test's own that do not exist, each given as `--data`
/// to eight starts of the built program, spawned one right after the other and killed in that
/// order as soon as the last is spawned, so that each is cut short at the step it reached;
/// then to one start more.
///
/// Expected behavior:
/// - the last start exits 0;
/// - it gives the token that the killed starts kept, where they kept one, and the one the
///   file `token` then holds.
#[test]
fn starts_of_the_program_killed_at_any_step_leave_the_token_whole_or_none() {
    for round in 0..16 {
        let data = missing(&format!("serve-killed-{round}"));
        let mut starts: Vec<_> = (0..8)
            .map(|_| {
                start_on(&data)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .unwrap()
            })
            .collect();
        for start in &mut starts {
            // One that has already ended cannot be killed, which leaves it as it ended.
            let _ = start.kill();
            start.wait().unwrap();
        }
        let left = token_in(&data);
        let next = start_on(&data).output().unwrap();
        let (status, token) = gave(&next);
        assert_eq!(
            status,
            Some(0),
            "round {round}: {}",
            String::from_utf8_lossy(&next.stderr)
        );
        assert_eq!(left.or_else(|| token.clone()), token, "round {round}");
        assert_eq!(token_in(&data), token, "round {round}");
    }
}
