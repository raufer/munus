// SPDX-License-Identifier: Apache-2.0
//! The bounds on a caller: a body past its bound refused whether it declares or sends it; a head
//! past its bound answered by hyper before any route; a caller that sends its head or its body
//! slowly cut off, holding no other up; past the bound on connections, a caller waits for a slot,
//! no longer than a slow one holds it; and the standard bound on a body is the wire's.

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
/// in chunks, and one that declares more than twice the bound at once; a body of the bound is read.
///
/// Scenario: a server whose bound on a body is 1 KiB, over a machine that answers every read.
/// Ana sends a read of 1025 bytes, the read and spaces after it, that declares its length; the
/// same sent in chunks; a read that declares 2049 bytes and sends none; and one of 1024 bytes.
///
/// Expected behavior:
/// - the first three are answered 413 `too_large`, its `bound` `1024`;
/// - the fourth is answered 200;
/// - the machine is asked the fourth alone.
#[test]
fn a_body_past_its_bound_is_refused_whether_it_declares_or_sends_it() {
    let served = Served::start(answering(a_seat()), QUICK);
    let declared = served.post("reads", &padded(1025));
    let past_twice = served.post("reads", "").with("content-length", "2049");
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
        past_twice.send(),
        served.post("reads", &padded(1024)).send(),
    ];

    for answer in &answers[..3] {
        let problem = answer.problem();
        assert_eq!(
            (answer.status, problem.refusal().reason()),
            (413, &Open::Known(Reason::TooLarge))
        );
        assert_eq!(problem.refusal().details()["bound"], "1024");
    }
    assert_eq!(answers[3].status, 200, "{:?}", answers[3]);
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

/// A call refused before its body is read has its body read off first, so that the caller reads
/// the refusal whole, never a reset, however often it is made.
///
/// Scenario: a server whose bound on a body is 64 KiB, over a machine that answers every call.
/// Calls each carrying a body of 100 KiB, past the bound and within twice it, each made twenty
/// times on a connection of its own, the caller writing the whole body before it reads: one
/// lacking the token; one naming another host; one to a path no route has; a `GET` of `reads`;
/// one with no principal; one to a space not served; and a read that declares its 100 KiB.
///
/// Expected behavior:
/// - every one of the 140 is answered whole: 401, 421, 404, 405, 400, 404 and 413, each its
///   problem, and the server closed each connection after it;
/// - the machine is asked nothing.
#[test]
fn a_call_refused_before_its_body_is_read_has_it_read_off_and_its_answer_comes_whole() {
    let bounds = munus_api_http::Bounds {
        body: 65_536,
        ..QUICK
    };
    let served = Served::start(answering(a_seat()), bounds);
    let body = padded(102_400);
    let read = served.post("reads", &body);
    let calls = [
        (read.clone().without("authorization"), 401),
        (read.clone().with("host", "evil.example"), 421),
        (served.call("POST", "/nowhere", &body), 404),
        (served.call("GET", "/v1/spaces/dev/reads", &body), 405),
        (read.clone().without("munus-principal"), 400),
        (
            served.call("POST", "/v1/spaces/elsewhere/reads", &body),
            404,
        ),
        (read, 413),
    ];

    let answers: Vec<(u16, Answer)> = (calls.iter())
        .flat_map(|(call, status)| (0..20).map(move |_| (*status, call.send())))
        .collect();

    assert_eq!(answers.len(), 140);
    for (status, answer) in &answers {
        assert_eq!(
            (answer.status, answer.closed),
            (*status, true),
            "{answer:?}"
        );
        let _problem = answer.problem();
    }
    assert_eq!(served.machine.asked(), []);
}

/// A server of the standard bounds takes a body of the wire's bound and refuses one a byte longer,
/// naming that bound, so that what a client withholds is what the server refuses.
///
/// Scenario: a server of the standard bounds, over a machine that answers every read. Ana sends a
/// read of the wire's `BODY_BOUND` bytes, the read and spaces after it, and one a byte longer.
///
/// Expected behavior:
/// - the first is answered 200;
/// - the second is answered 413 `too_large`, its `bound` the wire's;
/// - the machine is asked the first alone.
#[test]
fn a_server_of_the_standard_bounds_takes_a_body_of_the_wire_s_bound_and_refuses_one_byte_more() {
    let served = Served::start(answering(a_seat()), munus_api_http::Bounds::STANDARD);

    let answers = [
        served.post("reads", &padded(wire::BODY_BOUND)).send(),
        served.post("reads", &padded(wire::BODY_BOUND + 1)).send(),
    ];

    assert_eq!(answers[0].status, 200, "{}", answers[0].status);
    let problem = answers[1].problem();
    assert_eq!(
        (answers[1].status, problem.refusal().reason()),
        (413, &Open::Known(Reason::TooLarge))
    );
    assert_eq!(
        problem.refusal().details()["bound"],
        wire::BODY_BOUND.to_string()
    );
    assert_eq!(served.machine.asked().len(), 1);
}
