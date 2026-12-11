// SPDX-License-Identifier: Apache-2.0
//! Each refusal reaches the client as its problem, of the status its line says, and as its class:
//! the plane's, an act not built, a space not served and a token not the server's.

use client::{Class, Client};
use wire::{Open, Problem, Reason, Refusal, Text};

use super::served::{World, act, dev};

/// Ana's send to `agent/bo`.
const SEND: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#;

/// The problem a call refused with, which says its line's status.
fn problem<T: std::fmt::Debug>(called: Result<T, client::Failure>) -> Problem {
    let failure = called.unwrap_err();
    let Class::Refused(problem) = failure.class() else {
        panic!("a refusal was expected: {failure:?}");
    };
    assert!(failure.retry().is_none(), "{failure:?}");
    (**problem).clone()
}

/// Each refusal reaches the client as the server's problem, decided, with no retry handed back.
///
/// Scenario: a space served over HTTP where ana and bo registered and ana sent bo `status?` under
/// `a1`. Through the client, ana sends another act under `a1`; an act that names a capacity; and
/// her send to a space the server does not serve.
///
/// Expected behavior:
/// - the act under `a1` is refused 409 `id_conflict`, naming `task-1` as recorded;
/// - the act in a capacity is refused 501, the problem `not_built` whose `stop` is the machine's
///   words and nothing more;
/// - the send to another space is refused 404 `unknown_space`;
/// - none hands back a retry: each is decided.
#[test]
fn each_refusal_reaches_the_client_as_its_problem() {
    let world = World::new("routes-refused", &["ana", "bo"]);
    let ana = world.client("ana");
    ana.act(&dev(), &act(SEND)).unwrap();
    let other = SEND.replace("status?", "other?");
    let in_a_capacity = SEND.replace(r#""a1""#, r#""a3""#).replace(
        r#","declared""#,
        r#","capacity":{"seat":"agent/bo"},"declared""#,
    );

    let conflict = problem(ana.act(&dev(), &act(&other)));
    let capacity = problem(ana.act(&dev(), &act(&in_a_capacity)));
    let elsewhere = problem(ana.act(&Text::new("elsewhere").unwrap(), &act(SEND)));

    assert_eq!(
        (conflict.status(), conflict.refusal().reason()),
        (409, &Open::Known(Reason::IdConflict))
    );
    assert_eq!(conflict.refusal().details()["recorded"], "task-1");
    let stop = Text::new("the machine reads no act from the wire that names a capacity").unwrap();
    assert_eq!(
        capacity,
        Problem::new(Refusal::not_built(&stop), 501, None).unwrap()
    );
    assert_eq!(
        (elsewhere.status(), elsewhere.refusal().reason()),
        (404, &Open::Known(Reason::UnknownSpace))
    );
}

/// A client whose token is not the server's is not let in, whatever it calls.
///
/// Scenario: a space served over HTTP; a client of ana's with another token sends an act, and
/// reads.
///
/// Expected behavior:
/// - both fail unauthenticated.
#[test]
fn a_client_whose_token_is_not_the_server_s_is_not_let_in() {
    let world = World::new("routes-token", &["ana"]);
    let stranger = Client::new(
        world.address,
        "dev_ffffffffffffffffffffffffffffffff",
        &Text::new("ana").unwrap(),
    )
    .unwrap();
    let read: wire::Read =
        serde_json::from_str(r#"{"as":{"seat":"agent/ana"},"of":{"seat":"agent/ana"}}"#).unwrap();

    let acted = stranger.act(&dev(), &act(SEND)).map(|_| ());
    let seen = stranger.read(&dev(), &read).map(|_| ());

    assert_eq!(
        [acted.unwrap_err().class(), seen.unwrap_err().class()],
        [&Class::Unauthenticated, &Class::Unauthenticated]
    );
}
