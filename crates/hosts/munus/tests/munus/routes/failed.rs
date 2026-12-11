// SPDX-License-Identifier: Apache-2.0
//! What the store or the anchor failed is answered by what failed, as the client reads its status:
//! a store that did not answer, or whose answer to a commit was lost, 503 `unavailable`, the one
//! status of `transient`; a call the store has not built 501 `not_built`; any other failure 500
//! `internal_error`; and the server tells its host each, with the store's own words, which no
//! answer carries.

use machine::Failed;
use store::Error;
use store_suite::Point;
use wire::{Open, Problem, Reason};

use super::served::World;

/// Ana's send to `agent/bo` under the id `id`, saying `said`.
fn send(id: &str, said: &str) -> String {
    format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{said}"}}"#
    )
}

/// The status of the answer `raw` and the problem it carries, which says that same status.
fn refused(raw: &[u8]) -> (u16, Problem) {
    let answer = String::from_utf8_lossy(raw);
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    let status: u16 = head.split(' ').nth(1).unwrap().parse().unwrap();
    let problem: Problem = serde_json::from_str(body).unwrap();
    assert_eq!(problem.status(), status, "{answer}");
    assert!(head.contains("\r\nmunus-mode: development"), "{answer}");
    (status, problem)
}

/// What the store or the anchor failed is answered by its own status and reason, each read once,
/// byte for byte.
///
/// Scenario: a space served over HTTP where ana and bo registered. Ana sends bo five acts, each by
/// itself: as the store fails its next commit before taking it, which the machine cannot tell
/// from a commit whose answer was lost; as it loses the answer to its next commit; as the anchor
/// does not answer its next call; as the anchor answers its next call that the call is not built;
/// and as the anchor answers its next call that what it holds does not read back.
///
/// Expected behavior:
/// - the first three are answered 503 `unavailable`, of the code `transient`;
/// - the fourth 501 `not_built`, its `stop` the store's own words;
/// - the fifth 500 `internal_error`, with no detail;
/// - the server told its host of each of the five, in order, as the machine failed it: the first
///   two unsure, the last three the store's error.
#[test]
fn what_the_store_or_the_anchor_failed_is_answered_by_its_own_status() {
    let world = World::new("routes-failed", &["ana", "bo"]);
    let arm = |error| *world.anchor.lock().unwrap() = Some(error);

    world.machine.store().arm(Point::BeforeTheCommit);
    let unanswered = world.sent(&world.post("ana", "acts", &send("a1", "one?")));
    world.machine.store().arm(Point::BeforeTheAnswer);
    let lost = world.sent(&world.post("ana", "acts", &send("a2", "two?")));
    arm(Error::Unavailable);
    let unanswering = world.sent(&world.post("ana", "acts", &send("a3", "three?")));
    arm(Error::NotBuilt);
    let not_built = world.sent(&world.post("ana", "acts", &send("a4", "four?")));
    arm(Error::Unreadable);
    let unreadable = world.sent(&world.post("ana", "acts", &send("a5", "five?")));

    let reason = |(status, problem): (u16, Problem)| (status, problem.refusal().reason().clone());
    let known = |reason| Open::Known(reason);
    assert_eq!(
        reason(refused(&unanswered)),
        (503, known(Reason::Unavailable))
    );
    assert_eq!(reason(refused(&lost)), (503, known(Reason::Unavailable)));
    assert_eq!(
        reason(refused(&unanswering)),
        (503, known(Reason::Unavailable))
    );
    let (status, problem) = refused(&not_built);
    assert_eq!(
        (status, problem.refusal().details()["stop"].as_str()),
        (501, Some("the store has not built this call"))
    );
    let (status, problem) = refused(&unreadable);
    assert_eq!(
        (status, problem.refusal().reason()),
        (500, &known(Reason::InternalError))
    );
    assert!(problem.refusal().details().is_empty());
    assert_eq!(
        *world.told.lock().unwrap(),
        [
            Failed::Unsure(Error::Unavailable),
            Failed::Unsure(Error::Unavailable),
            Failed::Store(Error::Unavailable),
            Failed::Store(Error::NotBuilt),
            Failed::Store(Error::Unreadable),
        ]
    );
}
