// SPDX-License-Identifier: Apache-2.0
//! The bound on a body, the wire's `BODY_BOUND`: a call within it is sent, and one past it is
//! withheld before anything is sent, since the server would refuse it and might be read as a
//! reset; an act withheld so is sure not to be recorded, and a retry as unsure as it was.

use munus_client::{Class, Retry, Withheld};
use serde_json::json;
use wire::{BODY_BOUND, MadeAs, Pull, Read, Receipt, Signal, Text, Thing};

use crate::given::{bo, client, principal, sent, space, written};
use crate::scripted::{Scripted, Step};

/// The act `s1`, whose content is a text of `x`s, written in `length` bytes.
fn of_length(length: usize) -> wire::Act {
    let empty = written(&sent(json!(""))).len();
    sent(json!("x".repeat(length - empty)))
}

/// An act written in the bound's bytes is sent, and one a byte past it is withheld, sure not to be
/// recorded.
///
/// Scenario: a scripted server that answers each act with the receipt the plane makes of it. The
/// client sends `s1` with a content that makes it `BODY_BOUND` bytes as the wire writes it, the
/// most a server takes; then `s1` with a content one byte longer.
///
/// Expected behavior:
/// - the first is answered with its receipt, and the server heard its `BODY_BOUND` bytes;
/// - the second is withheld as too large, with no retry: nothing was sent, so it is not recorded;
/// - the server heard nothing more.
#[test]
fn an_act_in_the_bound_s_bytes_is_sent_and_one_a_byte_past_it_is_withheld() {
    let server = Scripted::start(vec![Step::Receipt]);
    let (within, past) = (of_length(BODY_BOUND), of_length(BODY_BOUND + 1));

    let sent_within = client(server.address()).act(&space(), &within);
    let heard = server.heard();
    let withheld = client(server.address()).act(&space(), &past).unwrap_err();

    assert_eq!(written(&past).len(), BODY_BOUND + 1);
    assert_eq!(sent_within, Ok(Receipt::new(&within).unwrap()));
    assert_eq!(heard.body.len(), BODY_BOUND);
    assert_eq!(
        (withheld.class(), withheld.retry()),
        (&Class::Withheld(Withheld::TooLarge), None)
    );
    assert_eq!(server.rest(), []);
}

/// A retry whose act is past the bound is withheld, and as unsure as it was.
///
/// Scenario: the text of a retry of `s1` by `ana`, to a scripted server that would answer with
/// the act's receipt, whose act is a byte past `BODY_BOUND`, as a retry written by a client that
/// did not hold the bound would be; a client of that server, as `ana`, sends it again.
///
/// Expected behavior:
/// - it is withheld as too large, and hands the same retry back: it may have landed before;
/// - the server heard nothing.
#[test]
fn a_retry_whose_act_is_past_the_bound_is_withheld_and_as_unsure_as_it_was() {
    let server = Scripted::start(vec![Step::Receipt]);
    let text = json!({
        "server": format!("http://{}", server.address()),
        "principal": principal().as_str(),
        "space": space().as_str(),
        "id": "s1",
        "body": written(&of_length(BODY_BOUND + 1)),
    });
    let retry: Retry = serde_json::from_value(text).unwrap();

    let withheld = client(server.address()).again(&retry).unwrap_err();

    assert_eq!(
        (withheld.class(), withheld.retry()),
        (&Class::Withheld(Withheld::TooLarge), Some(&retry))
    );
    assert_eq!(server.rest(), []);
}

/// A signal, a read and a wait past the bound are each withheld, and nothing is sent.
///
/// Scenario: a scripted server that would answer 200; the client sends a pull of a task whose id
/// is `BODY_BOUND` bytes, a read of that task, and a wait of a second on it.
///
/// Expected behavior:
/// - each is withheld as too large, with no retry;
/// - the server heard nothing.
#[test]
fn a_signal_a_read_and_a_wait_past_the_bound_are_each_withheld() {
    let server = Scripted::start(vec![Step::Answer(200, "{}".to_owned())]);
    let task = Text::new(&"t".repeat(BODY_BOUND)).unwrap();
    let pull = Signal::Pull(Pull::new(
        bo(),
        Text::new("u1").unwrap(),
        vec![task.clone()],
    ));
    let read = Read::new(MadeAs::Seat(bo().seat), Thing::Task(task));
    let client = client(server.address());

    let failures = [
        client.signal(&space(), &pull).unwrap_err(),
        client.read(&space(), &read).unwrap_err(),
        client.wait(&space(), &read, 1).unwrap_err(),
    ];

    for failure in &failures {
        assert_eq!(
            (failure.class(), failure.retry()),
            (&Class::Withheld(Withheld::TooLarge), None)
        );
    }
    assert_eq!(server.rest(), []);
}
