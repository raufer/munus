// SPDX-License-Identifier: Apache-2.0
//! A server stopped by a signal: it lets every held wait go, says `server.stopped` with why, and
//! its process ends with `0`.

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::time::Duration;

use super::running::{RULE, Running, WITHIN, act, dev, registration};

/// Ana's send to `agent/bo`, which opens `task-1`.
const SEND: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#;

/// Returns a connection on which ana holds a wait of a minute on `task-1`, its call sent whole.
fn waiting(running: &Running) -> TcpStream {
    let address = running.address();
    let token = running.ready().unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let body = r#"{"as":{"seat":"agent/ana"},"of":{"task":"task-1"}}"#;
    let mut stream = TcpStream::connect(address).unwrap();
    let call = format!(
        "POST /v1/spaces/dev/waits?seconds=60 HTTP/1.1\r\nhost: 127.0.0.1:{}\r\nauthorization: Bearer {token}\r\nmunus-principal: ana\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        address.port(),
        body.len()
    );
    stream.write_all(call.as_bytes()).unwrap();
    stream.set_read_timeout(Some(WITHIN)).unwrap();
    stream
}

/// A signal stops a server: a wait it holds is let go, it says `server.stopped` with the signal,
/// and its process ends with `0`.
///
/// Scenario: two servers of the built program in memory, where the owner declared `agent`, ana and
/// bo registered and ana sent bo `status?`; on each, ana holds a wait of a minute on `task-1`.
/// Once the wait is held, the first is sent `SIGTERM`, and the second `SIGINT`.
///
/// Expected behavior:
/// - each wait's connection is closed with no answer, well within its minute;
/// - each server's last line is `server.stopped`, why `terminated` for the first and
///   `interrupted` for the second;
/// - each process has ended, with `0`, and wrote nothing to standard error.
#[test]
fn a_signal_stops_a_server_letting_its_held_wait_go() {
    let mut stopped = Vec::new();
    for signal in ["TERM", "INT"] {
        let mut running = Running::start(&["--port", "0"]);
        running.client("owner").act(&dev(), &act(RULE)).unwrap();
        for who in ["ana", "bo"] {
            running.client(who).act(&dev(), &registration(who)).unwrap();
        }
        running.client("ana").act(&dev(), &act(SEND)).unwrap();
        let mut wait = waiting(&running);
        let mut early = [0_u8; 1];
        wait.set_read_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        let held = wait.read(&mut early).is_err();
        wait.set_read_timeout(Some(WITHIN)).unwrap();

        let status = running.signalled(signal);
        let mut answer = Vec::new();
        let let_go = wait.read_to_end(&mut answer).is_ok();
        let out = running.out_once(|_| false);
        stopped.push((
            held,
            let_go,
            answer,
            out.lines().last().map(str::to_owned),
            status.and_then(|status| status.code()),
            running.err(),
        ));
    }

    let whys = ["terminated", "interrupted"];
    for ((held, let_go, answer, last, code, err), why) in stopped.into_iter().zip(whys) {
        assert!(held, "the wait was answered before the stop");
        assert!(
            let_go && answer.is_empty(),
            "{:?}",
            String::from_utf8_lossy(&answer)
        );
        assert_eq!(
            last,
            Some(format!(r#"{{"event":"server.stopped","why":"{why}"}}"#))
        );
        assert_eq!((code, err.as_str()), (Some(0), ""));
    }
}
