// SPDX-License-Identifier: Apache-2.0
//! The bounds on a caller: a body past its bound refused whether it declares or sends it; a head
//! past its bound answered by hyper before any route; a caller that sends its head or its body
//! slowly cut off, holding no other up; and past the bound on connections, a caller waits for a
//! slot, no longer than a slow one holds it.

use std::io::{Read as _, Write as _};
use std::net::TcpStream;
use std::time::Duration;

use wire::{Open, Reason};

use crate::routes::{READ, a_seat, answering};
use crate::served::{Answer, QUICK, Served, read, sent};

/// A read whose body is `READ` with spaces after it, `length` bytes in all.
fn padded(length: usize) -> String {
    format!("{READ}{}", " ".repeat(length - READ.len()))
}

/// Opens a connection to `served` and writes `bytes` on it, leaving it open.
fn opened(served: &Served, bytes: &[u8]) -> TcpStream {
    let mut stream = TcpStream::connect(served.address).unwrap();
    stream.write_all(bytes).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    stream
}

/// A body past its bound is refused `too_large`, 413, whether it declares its length or sends it
/// in chunks; a body of the bound is read.
///
/// Scenario: a server whose bound on a body is 1 KiB, over a machine that answers every read.
/// Ana sends a read that declares 1025 bytes and sends none; one sent in chunks, 1025 bytes in
/// all; and one of 1024 bytes, the read and spaces after it.
///
/// Expected behavior:
/// - the first two are answered 413 `too_large`, its `bound` `1024`;
/// - the third is answered 200;
/// - the machine is asked the third alone.
#[test]
fn a_body_past_its_bound_is_refused_whether_it_declares_or_sends_it() {
    let served = Served::start(answering(a_seat()), QUICK);
    let declared = served.post("reads", "").with("content-length", "1025");
    let body = padded(1025).into_bytes();
    let mut chunked = served
        .post("reads", "")
        .without("content-length")
        .with("transfer-encoding", "chunked");
    let (first, rest) = body.split_at(512);
    chunked.body = [b"200\r\n", first, b"\r\n201\r\n", rest, b"\r\n0\r\n\r\n"].concat();

    let answers = [
        declared.send(),
        chunked.send(),
        served.post("reads", &padded(1024)).send(),
    ];

    for answer in &answers[..2] {
        let problem = answer.problem();
        assert_eq!(
            (answer.status, problem.refusal().reason()),
            (413, &Open::Known(Reason::TooLarge))
        );
        assert_eq!(problem.refusal().details()["bound"], "1024");
    }
    assert_eq!(answers[2].status, 200, "{:?}", answers[2]);
    assert_eq!(served.machine.asked().len(), 1);
}

/// A head past its bound, in bytes or in headers, is answered by hyper's own 431 before any
/// route, carrying no problem.
///
/// Scenario: a server whose bounds on a head are 16 KiB and 32 headers. Ana sends a read with a
/// header of 20,000 bytes, and one with 40 headers more.
///
/// Expected behavior:
/// - each is answered 431, with an empty body and no `munus-mode`;
/// - the machine is asked nothing.
#[test]
fn a_head_past_its_bound_is_answered_431_by_hyper_before_any_route() {
    let served = Served::start(answering(a_seat()), QUICK);
    let long = served
        .post("reads", READ)
        .also("x-long", &"a".repeat(20_000));
    let many = (0..40).fold(served.post("reads", READ), |call, at| {
        call.also(&format!("x-{at}"), "a")
    });

    let answers = [long.send(), many.send()];

    for answer in answers {
        assert_eq!(
            (
                answer.status,
                answer.body.as_str(),
                answer.header("munus-mode")
            ),
            (431, "", None),
            "{answer:?}"
        );
    }
    assert_eq!(served.machine.asked(), []);
}

/// A caller that sends its head slowly, or its body, is cut off with no answer once its time is
/// out, and another caller is served meanwhile.
///
/// Scenario: a server whose bounds on a head's and a body's time are a quarter of a second. One
/// caller sends half a head and stops; another sends a whole head declaring 40 bytes of body,
/// sends 10, and stops. Meanwhile ana sends a read.
///
/// Expected behavior:
/// - ana's read is answered 200;
/// - each slow caller's connection is closed with no answer;
/// - the machine is asked ana's read alone.
#[test]
fn a_slow_caller_is_cut_off_with_no_answer_and_holds_no_other_up() {
    let served = Served::start(answering(a_seat()), QUICK);
    let call = served.post("reads", READ).with("content-length", "40");
    let bytes = call.bytes();
    let head_end = bytes
        .windows(4)
        .position(|four| four == b"\r\n\r\n")
        .unwrap()
        + 4;
    let mut slow_head = opened(&served, &bytes[..head_end / 2]);
    let mut slow_body = opened(&served, &bytes[..head_end + 10]);

    let answered = served.post("reads", READ).send();
    let cut = [read(&mut slow_head), read(&mut slow_body)];

    assert_eq!(answered.status, 200, "{answered:?}");
    let none = |answer: &Answer| answer.closed && answer.raw.is_empty();
    assert!(cut.iter().all(none), "{cut:?}");
    assert_eq!(served.machine.asked().len(), 1);
}

/// Past the bound on connections, a caller waits for a slot, and no longer than a slow caller
/// holds one.
///
/// Scenario: a server that holds two connections at once, whose bound on a head's time is a
/// quarter of a second. Two callers connect and send nothing; then ana sends a read.
///
/// Expected behavior:
/// - ana's read is answered 200;
/// - by then the server has closed the first silent caller's connection, with no answer.
#[test]
fn past_the_bound_on_connections_a_caller_waits_for_a_slot_and_no_longer() {
    let bounds = munus_api_http::Bounds {
        connections: 2,
        ..QUICK
    };
    let served = Served::start(answering(a_seat()), bounds);
    let mut silent = [opened(&served, b""), opened(&served, b"")];

    let answered = sent(served.address, &served.post("reads", READ).bytes());

    assert_eq!(answered.status, 200, "{answered:?}");
    silent[0]
        .set_read_timeout(Some(Duration::from_millis(50)))
        .unwrap();
    let mut rest = Vec::new();
    let closed = silent[0].read_to_end(&mut rest).map(|_| rest.len());
    assert_eq!(closed.ok(), Some(0));
    drop(silent);
}
