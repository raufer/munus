// SPDX-License-Identifier: Apache-2.0
//! A stop: the server accepts no more, drops every connection it holds, and its run returns.

use std::net::TcpStream;
use std::time::Duration;

use munus_api_http::Bounds;

use crate::routes::{READ, a_seat, answering};
use crate::served::{QUICK, Served, read};

/// A stop drops every connection the server holds, and its run returns; nothing is accepted
/// after it.
///
/// Scenario: a server whose bound on a head's time is a minute. One caller connects and sends half
/// a read's head; then the server is stopped.
///
/// Expected behavior:
/// - the run returns without a failure;
/// - the caller's connection is closed with no answer, long before its minute;
/// - a connection to the server's address is then refused.
#[test]
fn a_stop_drops_every_connection_and_the_run_returns() {
    let bounds = Bounds {
        head_time: Duration::from_secs(60),
        ..QUICK
    };
    let mut served = Served::start(answering(a_seat()), bounds);
    let address = served.address;
    let bytes = served.post("reads", READ).bytes();
    let mut held = TcpStream::connect(address).unwrap();
    std::io::Write::write_all(&mut held, &bytes[..20]).unwrap();
    held.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let answered = served.post("reads", READ).send();

    let ran = served.stop();
    let cut = read(&mut held);

    assert_eq!(answered.status, 200);
    assert!(ran.is_ok(), "{ran:?}");
    assert_eq!((cut.closed, cut.raw.len()), (true, 0));
    assert!(TcpStream::connect(address).is_err());
}
