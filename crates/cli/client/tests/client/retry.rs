// SPDX-License-Identifier: Apache-2.0
//! The literal retry as a value that outlives the process: written as a text that holds no token,
//! read back, sent by a later client of the same server and principal, and withheld from any other.

use munus_client::{Class, Client, Failure, Retry, Withheld};
use serde_json::json;
use wire::{Act, Text};

use crate::given::{TOKEN, act, client, once, principal, receipt, space, written};
use crate::scripted::{Scripted, Step};

/// The failure of `act()`, sent once to `server`, whose script drops its first connection.
fn dropped(server: &Scripted) -> Failure {
    once(server.address()).act(&space(), &act()).unwrap_err()
}

/// A retry written as a text is read back and sent by a later client, byte for byte.
///
/// Scenario: a scripted server that closes the first connection without answering and answers the
/// second with the act's receipt. The act `a1` is sent once, and its retry is written as a text;
/// then a client made anew, of the same server and principal and another token, sends the retry
/// that the text is read back as.
///
/// Expected behavior:
/// - the text is one JSON object of the server's address, the principal `ana`, the space `dev`,
///   the id `a1` and the act as it was sent, in that order, and of nothing else;
/// - the retry read back is the one that was written;
/// - the later client is answered with the receipt;
/// - the server heard the same line and the same bytes twice.
#[test]
fn a_retry_written_as_a_text_is_read_back_and_sent_by_a_later_client_byte_for_byte() {
    let server = Scripted::start(vec![Step::Drop, Step::Answer(200, written(&receipt()))]);
    let failure = dropped(&server);

    let text = written(failure.retry().unwrap());
    let read: Retry = serde_json::from_str(&text).unwrap();
    let later = Client::new(server.address(), "dev_another", &principal()).unwrap();
    let answered = later.again(&read);

    let (first, second) = (server.heard(), server.heard());
    assert_eq!(
        text,
        format!(
            r#"{{"server":"{}","principal":"ana","space":"dev","id":"a1","body":{}}}"#,
            server.address(),
            written(&written(&act()))
        )
    );
    assert_eq!(Some(&read), failure.retry());
    assert_eq!(answered, Ok(receipt()));
    assert_eq!((&second.line, &second.body), (&first.line, &first.body));
}

/// Neither a retry nor the failure that hands it back shows the client's token.
///
/// Scenario: an act left unsure by a server that closed the connection; its retry written as a
/// text, and the failure with its retry as a log would show them.
///
/// Expected behavior:
/// - neither holds the token.
#[test]
fn neither_a_retry_nor_its_failure_shows_the_token() {
    let server = Scripted::start(vec![Step::Drop]);
    let failure = dropped(&server);

    let text = written(failure.retry().unwrap());
    let logged = format!("{failure:?} {failure}");

    assert!(!text.contains(TOKEN), "{text}");
    assert!(!logged.contains(TOKEN), "{logged}");
}

/// A retry is withheld from a client of another server or another principal, and is as unsure as it was.
///
/// Scenario: the retry of an act made by `ana`, dropped by a scripted server that would answer a
/// second request with the act's receipt; then it is sent by a client of another server as `ana`,
/// and by a client of the same server as `bo`, under whom the id `a1` would name another act (§9,
/// clause 3).
///
/// Expected behavior:
/// - the first is withheld for its server, and the second for its principal;
/// - each hands back the same retry;
/// - neither server heard a request, but for the first's own drop.
#[test]
fn a_retry_is_withheld_from_a_client_of_another_server_or_another_principal() {
    let first = Scripted::start(vec![Step::Drop, Step::Answer(200, written(&receipt()))]);
    let second = Scripted::start(vec![Step::Answer(200, written(&receipt()))]);
    let failure = dropped(&first);
    let retry = failure.retry().unwrap();
    let bo = Client::new(first.address(), TOKEN, &Text::new("bo").unwrap()).unwrap();

    let elsewhere = client(second.address()).again(retry).unwrap_err();
    let another = bo.again(retry).unwrap_err();

    assert_eq!(
        (elsewhere.class(), elsewhere.retry()),
        (&Class::Withheld(Withheld::AnotherServer), Some(retry))
    );
    assert_eq!(
        (another.class(), another.retry()),
        (&Class::Withheld(Withheld::AnotherPrincipal), Some(retry))
    );
    assert_eq!((first.rest().len(), second.rest().len()), (1, 0));
}

/// A text that does not hold one act, its server and its principal is no retry.
///
/// Scenario: the text of a retry of the act `a1`, changed once in each way: without its principal;
/// without its server; with a body that is not an act; and with the id `a2` beside the act `a1`.
///
/// Expected behavior:
/// - each is refused, saying what is missing, what the wire says of the body, or that the two ids
///   differ.
#[test]
fn a_text_that_does_not_hold_one_act_its_server_and_its_principal_is_no_retry() {
    let body = written(&act());
    let whole = json!({"server": "127.0.0.1:7117", "principal": "ana", "space": "dev", "id": "a1", "body": body});
    let without = |field: &str| {
        let mut text = whole.clone();
        text.as_object_mut().unwrap().remove(field);
        text
    };
    let with = |field: &str, value: &str| {
        let mut text = whole.clone();
        text[field] = value.into();
        text
    };
    let not_an_act = serde_json::from_str::<Act>("{}").unwrap_err();
    let cases = [
        (without("principal"), "missing field `principal`".to_owned()),
        (without("server"), "missing field `server`".to_owned()),
        (
            with("body", "{}"),
            format!("the retry's `body` is not an act: {not_an_act}"),
        ),
        (
            with("id", "a2"),
            "the retry's `body` is the act `a1`, and its `id` is `a2`".to_owned(),
        ),
    ];

    assert!(serde_json::from_value::<Retry>(whole.clone()).is_ok());
    for (text, said) in cases {
        let refused = serde_json::from_value::<Retry>(text).unwrap_err();
        assert_eq!(refused.to_string(), said);
    }
}

/// An act that no server could read is withheld, and hands back no retry.
///
/// Scenario: an act `a1` that states the whole number 9007199254740993, past the largest the wire
/// reads, so that it has no digest to know its receipt by; a scripted server that would answer with
/// the receipt of `a1`.
///
/// Expected behavior:
/// - the act is withheld as one that no server could read, saying what the wire says of the
///   number;
/// - it hands back no retry: nothing was sent, and sent again it would be withheld again;
/// - the server heard nothing.
#[test]
fn an_act_that_no_server_could_read_is_withheld_and_hands_back_no_retry() {
    let server = Scripted::start(vec![Step::Answer(200, written(&receipt()))]);
    let mut past = act();
    past.declared = vec![json!(9_007_199_254_740_993_u64)];
    let said = serde_json::from_str::<Act>(&written(&past))
        .unwrap_err()
        .to_string();

    let failure = client(server.address()).act(&space(), &past).unwrap_err();

    assert_eq!(
        (failure.class(), failure.retry()),
        (&Class::Withheld(Withheld::Unreadable { said }), None)
    );
    assert_eq!(server.rest(), []);
}
