// SPDX-License-Identifier: Apache-2.0
//! The receipt the plane makes of an act, taken as that act's whatever the act carries: a content,
//! values it states, or both, sent once or again from a retry read back. A receipt names the act's
//! digest, which covers both, so a client that took its own digest of less would call every such
//! act unsure.

use munus_client::{Failure, Retry};
use serde_json::json;
use wire::{Act, ActName, Content, MadeAs, Receipt, Text};

use crate::given::{bo, client, once, said, sent, space, written};
use crate::scripted::{Scripted, Step};

/// The act `c1`, a send made as `agent/bo` that states nothing and carries a content alone.
fn told() -> Act {
    let mut act = Act::new(
        Text::new("c1").unwrap(),
        ActName::Send,
        MadeAs::Seat(bo().seat),
    );
    act.content = Some(Content::new(said()));
    act
}

/// The act `t1`, a take made as `agent/bo` that states the task it takes and carries no content.
fn taken() -> Act {
    let mut act = Act::new(
        Text::new("t1").unwrap(),
        ActName::Take,
        MadeAs::Seat(bo().seat),
    );
    act.declared = vec![json!(["task", "task-1"])];
    act
}

/// Returns `act` with its content left out, and with what it states left out.
fn stripped(act: &Act) -> [Act; 2] {
    let mut bare = act.clone();
    bare.content = None;
    let mut unstated = act.clone();
    unstated.declared = Vec::new();
    [bare, unstated]
}

/// An act is sure of the receipt the plane makes of it, whatever it carries: a content, values it
/// states, or both.
///
/// Scenario: a scripted server that answers each act with the receipt the plane makes of the act
/// it heard, read from the bytes it heard. The client sends three acts to the space `dev`: `c1`,
/// a send with a content and nothing stated; `t1`, a take that states its task and has no
/// content; and `s1`, a send that states its seat and deadline and carries a content of text,
/// numbers and an object.
///
/// Expected behavior:
/// - each act's digest differs from that of the act without its content, or without what it
///   states, wherever it has either, so a receipt tells them apart;
/// - each call answers the receipt of its own act, its id and its digest;
/// - the server heard each act as the wire writes it, once.
#[test]
fn an_act_is_sure_of_the_receipt_the_plane_makes_of_it_whatever_it_carries() {
    let server = Scripted::start(vec![Step::Receipt]);
    let acts = [told(), taken(), sent(said())];

    let answered: Vec<_> = acts
        .iter()
        .map(|act| client(server.address()).act(&space(), act))
        .collect();

    for act in &acts {
        for less in stripped(act).iter().filter(|less| *less != act) {
            assert_ne!(less.digest().unwrap(), act.digest().unwrap(), "{less:?}");
        }
    }
    let receipts: Vec<Result<Receipt, Failure>> = acts
        .iter()
        .map(|act| Ok(Receipt::new(act).unwrap()))
        .collect();
    assert_eq!(answered, receipts);
    let heard: Vec<String> = (0..3).map(|_| server.heard().body).collect();
    assert_eq!(heard, acts.iter().map(written).collect::<Vec<_>>());
    assert_eq!(server.rest(), []);
}

/// A retry of an act with a content and stated values, read back from its text, is sure of the
/// receipt the plane makes of it.
///
/// Scenario: a scripted server that closes the first connection without answering, then answers
/// with the receipt the plane makes of the act it heard. The client sends `s1`, which states its
/// seat and deadline and carries a content, once; its retry is written as a text, read back, and
/// sent by the same client.
///
/// Expected behavior:
/// - the act is left unsure, with its retry;
/// - the retry read back is answered with the act's receipt;
/// - the server heard the same bytes twice.
#[test]
fn a_retry_of_an_act_with_a_content_and_stated_values_is_sure_of_its_receipt() {
    let server = Scripted::start(vec![Step::Drop, Step::Receipt]);
    let act = sent(said());

    let failure = once(server.address()).act(&space(), &act).unwrap_err();
    let read: Retry = serde_json::from_str(&written(failure.retry().unwrap())).unwrap();
    let answered = client(server.address()).again(&read);

    assert_eq!(answered, Ok(Receipt::new(&act).unwrap()));
    let (first, second) = (server.heard(), server.heard());
    assert_eq!(
        (&first.body, &second.body),
        (&written(&act), &written(&act))
    );
}
