// SPDX-License-Identifier: Apache-2.0
//! A server of the built program whose standard output nobody reads: it serves on, and a signal
//! still ends it, its last lines left unwritten.

use std::io::{Read as _, Write as _};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use client::{Client, Server};
use wire::{AgentSeat, Text};

use super::running::{RULE, WITHIN, act, dev};

/// How long the pipe takes no more of the test's own writes before the test reads it as full.
const FULL: Duration = Duration::from_millis(300);

/// A signal ends a server whose standard output nobody reads, though `server.stopped` cannot be
/// written: it exits `1` within its bound, and writes no note to a stream that may be as full.
///
/// Scenario: the built program in memory, its standard output a pipe of the test's own. The
/// test reads its ready line, then reads nothing more, and writes to the pipe itself until the
/// pipe takes no more. The owner declares `agent` through the client; then the server is sent
/// `SIGTERM`.
///
/// Expected behavior:
/// - the owner's act lands while the pipe is full;
/// - the process ends within three seconds of the signal, exiting `1`, and writes nothing to
///   standard error.
#[test]
fn a_signal_ends_a_server_whose_output_nobody_reads() {
    let (reader, writer) = std::io::pipe().unwrap();
    let mut filling = writer.try_clone().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(["serve", "--port", "0"])
        .current_dir(PathBuf::from(env!("CARGO_TARGET_TMPDIR")))
        .env_clear()
        .stdout(writer)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (tell, told) = channel();
    let _reading = thread::spawn(move || {
        let mut reader = reader;
        let (mut line, mut byte) = (Vec::new(), [0_u8; 1]);
        while reader.read(&mut byte).is_ok_and(|read| read == 1) && byte[0] != b'\n' {
            line.push(byte[0]);
        }
        tell.send((line, reader))
    });
    let (line, reader) = told.recv_timeout(WITHIN).unwrap();
    let ready: serde_json::Value = serde_json::from_slice(&line).unwrap();
    let (put, puts) = channel();
    let _filling =
        thread::spawn(
            move || {
                while filling.write_all(&[b'x'; 512]).is_ok() && put.send(()).is_ok() {}
            },
        );
    while puts.recv_timeout(FULL).is_ok() {}

    let server: Server = ready["api"].as_str().unwrap().parse().unwrap();
    let owner = Client::new(
        server,
        ready["token"].as_str().unwrap(),
        &Text::new("owner").unwrap(),
    )
    .unwrap()
    .seated(AgentSeat::new(Text::new("agent/owner").unwrap()))
    .deadline(Duration::from_secs(2));
    let landed = owner.act(&dev(), &act(RULE));
    let sent = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()
        .unwrap();
    // A channel no one sends on paces the looks at the process, a hundredth of a second apart.
    let (_pace, paced) = channel::<()>();
    let mut status = None;
    for _ in 0..300 {
        status = child.try_wait().unwrap();
        if status.is_some() {
            break;
        }
        let _paced = paced.recv_timeout(Duration::from_millis(10));
    }
    let _killed = child.kill();
    let mut err = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut err)
        .unwrap();
    drop(reader);

    assert!(landed.is_ok(), "{landed:?}");
    assert!(sent.success());
    assert_eq!(status.and_then(|status| status.code()), Some(1));
    assert_eq!(err, "");
}
