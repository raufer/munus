// SPDX-License-Identifier: Apache-2.0
//! A fault in the feed the space's follower reads on: an entry that does not read back, and one
//! given again after itself. Each stops the follower as that fault, at the page it meets it in.

use std::pin::pin;
use std::task::Poll;

use munus_machine::{Failed, follow};

use crate::journey::wait::{act, follows, poll, sent};
use crate::moving::Fed;
use crate::space::{agent, take};

/// What the follower of the space where ana sent `status?` to `agent/bo` stops with once bo takes
/// `task-1`, its feed answered as `fed` says from then on; and the pages of the feed it read.
fn followed(space: &str, fed: Fed) -> (Option<Failed>, usize) {
    let (_world, machine, bells) = sent(space, None);
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    machine.store().twist().feed(fed);
    assert!(
        act(
            &machine,
            "bo",
            Some(agent("bo")),
            "bo's take",
            take("task-1")
        )
        .is_ok()
    );

    let stopped = match poll(follower.as_mut()) {
        Poll::Ready(failed) => Some(failed),
        Poll::Pending => None,
    };
    (stopped, machine.store().feeds())
}

/// An entry of the feed that does not read back stops the follower as a fault, at its first page.
///
/// Scenario: the space where ana sent `status?` to `agent/bo`, its follower started at the head;
/// the store then answers each entry of its feed with bytes that no spelling reads back. Bo takes
/// `task-1`, which nudges the follower, polled once more.
///
/// Expected behavior:
/// - the follower stops, as a fault: the bytes are no JSON;
/// - it read one page of the feed.
#[test]
fn an_entry_of_the_feed_that_does_not_read_back_stops_the_follower_as_a_fault() {
    let stopped = followed("a feed unread", Fed::Garbled);

    assert_eq!(
        stopped,
        (
            Some(Failed::Fault(
                "bytes that are no JSON: expected value at line 1 column 1".to_owned()
            )),
            1
        )
    );
}

/// An entry the feed gives again after itself stops the follower as a fault, at its first page.
///
/// Scenario: the space where ana sent `status?` to `agent/bo`, its follower started at the head;
/// the store then gives each entry of its feed twice. Bo takes `task-1`, at revision 5, which
/// nudges the follower, polled once more.
///
/// Expected behavior:
/// - the follower stops, as a fault that names the entry given at 5 after 5;
/// - it read one page of the feed.
#[test]
fn an_entry_the_feed_gives_again_stops_the_follower_as_a_fault() {
    let stopped = followed("a feed again", Fed::Twice);

    assert_eq!(
        stopped,
        (
            Some(Failed::Fault(
                "the feed gave the entry at 5 of generation 1 after 5 of 1, which is not after it"
                    .to_owned()
            )),
            1
        )
    );
}
