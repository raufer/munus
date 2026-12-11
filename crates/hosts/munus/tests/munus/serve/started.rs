// SPDX-License-Identifier: Apache-2.0
//! A start of the built program in memory and on a directory: its ready line names the address
//! it listens on, which answers; and a start at a port that is taken prints its one refusal.

use std::io::{Read as _, Write as _};
use std::net::TcpStream;

use super::missing;
use super::running::Running;

/// Returns the status line of `GET /livez` at the address `ready` names.
fn healthy(running: &Running) -> String {
    let address = running.address();
    let mut stream = TcpStream::connect(address).unwrap();
    let head = format!(
        "GET /livez HTTP/1.1\r\nhost: 127.0.0.1:{}\r\n\r\n",
        address.port()
    );
    stream.write_all(head.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer.lines().next().unwrap_or_default().to_owned()
}

/// A start in memory, and one on a directory, each come to listen at the address its ready line
/// names, a port the system chose.
///
/// Scenario: the built program started with `--port 0`, in memory; and with `--data` naming a
/// directory of the test's own where nothing is. Each is asked `GET /livez` at the address its
/// ready line names, as soon as the line is read.
///
/// Expected behavior:
/// - the first ready line says the storage `memory`, the second `directory` with the data given,
///   each the mode `development`, the space `dev`, the owner `owner` and the clock `system`;
/// - neither port is `0`, and the two differ;
/// - each answers `HTTP/1.1 200 OK`;
/// - the second's token is the one its directory's file `token` keeps.
#[test]
fn a_start_in_memory_and_one_on_a_directory_listen_where_their_ready_lines_say() {
    let data = missing("munus-started");
    let in_memory = Running::start(&["--port", "0"]);
    let on_directory = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);

    let health = [healthy(&in_memory), healthy(&on_directory)];
    let (memory, directory) = (in_memory.ready().unwrap(), on_directory.ready().unwrap());

    assert_eq!(
        [&memory["storage"], &directory["storage"]],
        ["memory", "directory"]
    );
    assert_eq!(directory["data"], data.to_str().unwrap());
    for ready in [&memory, &directory] {
        assert_eq!(
            [
                &ready["mode"],
                &ready["space"],
                &ready["owner"],
                &ready["clock"]
            ],
            ["development", "dev", "owner", "system"]
        );
    }
    let ports = [in_memory.address().port(), on_directory.address().port()];
    assert!(
        ports[0] != 0 && ports[1] != 0 && ports[0] != ports[1],
        "{ports:?}"
    );
    assert_eq!(health, ["HTTP/1.1 200 OK", "HTTP/1.1 200 OK"]);
    let kept = std::fs::read_to_string(data.join("token")).unwrap();
    assert_eq!(directory["token"].as_str(), Some(kept.trim_end()));
}

/// A start at a port another server listens on prints its one refusal, a fault of the start whose
/// note says the change, and listens nowhere.
///
/// Scenario: a server started in memory at a port the system chose; then a second start at that
/// same port.
///
/// Expected behavior:
/// - the second prints one line, `ok: false`, the refusal `internal_error` with the arguments it
///   was given, and exits `1`;
/// - its standard error is the one note that another program listens at that port, with the
///   change.
#[test]
fn a_start_at_a_port_that_is_taken_prints_its_one_refusal() {
    let first = Running::start(&["--port", "0"]);
    let port = first.address().port().to_string();

    let mut second = Running::start(&["--port", &port]);
    let status = second.ended();
    let printed = second.out_once(|_| false);

    let line: serde_json::Value = serde_json::from_str(&printed).unwrap();
    assert_eq!(printed.lines().count(), 1, "{printed}");
    assert_eq!(
        (&line["ok"], &line["command"], &line["error"]["reason"]),
        (&false.into(), &"serve".into(), &"internal_error".into())
    );
    assert_eq!(
        line["args"],
        serde_json::json!({ "port": first.address().port() })
    );
    assert_eq!(status.and_then(|status| status.code()), Some(1));
    assert_eq!(
        second.err(),
        "note: `munus` stopped on a fault of its own: another program listens at the port that `--port` names on 127.0.0.1: stop it, or name another port with `--port`, `0` for one the system chooses.\n"
    );
}
