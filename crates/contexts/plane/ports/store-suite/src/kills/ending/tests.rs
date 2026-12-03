// SPDX-License-Identifier: Apache-2.0
//! What the harness reads of what the steps carried, judged over answers built by hand, with no
//! store and no process.

use std::future::ready;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use kernel::shape::ledger::{Grouped, Id, Measure, Space, Time, Window};
use kernel::shape::seats::{Region, Seat};
use store::{Begun, By, Commit, Counted, Era, Error, Ledger, Read, SeatHead, Step, Work};

use super::{Carried, carried};
use crate::fixture::{head_after, served_by};

/// Answers the three reads of what a step carries with what it holds, and nothing else.
struct Answers(Carried);

impl Ledger for Answers {
    fn read(&self, _: &Space, _: By) -> impl Future<Output = Result<Read, Error>> + Send {
        ready(Err(Error::NotBuilt))
    }

    fn served(&self, _: &Space, _: &Seat) -> impl Future<Output = Result<SeatHead, Error>> + Send {
        ready(Ok(self.0.0.clone()))
    }

    fn begun(&self, _: &Space, _: &Region) -> impl Future<Output = Result<Begun, Error>> + Send {
        ready(Ok(self.0.2))
    }

    fn worked(&self, _: &Space, _: &Id) -> impl Future<Output = Result<Work, Error>> + Send {
        ready(Ok(self.0.1))
    }

    fn counted(
        &self,
        _: &Space,
        _: (&Measure, &[Grouped]),
        _: Option<Window>,
        _: Time,
        _: Option<&Id>,
    ) -> impl Future<Output = Result<Counted, Error>> + Send {
        ready(Ok(self.0.3))
    }

    fn time(&self) -> impl Future<Output = Result<Time, Error>> + Send {
        ready(Err(Error::NotBuilt))
    }

    fn commit(&self, _: Step) -> impl Future<Output = Result<Commit, Error>> + Send {
        ready(Err(Error::NotBuilt))
    }
}

/// Returns what a right store gives back of what the steps up to `k` carried, at era 1.
fn right(k: u64) -> Carried {
    let (era, head) = (Era(1), head_after(k));
    (
        SeatHead {
            era,
            head,
            served: (1..=k).map(served_by).collect(),
        },
        Work {
            era,
            head,
            at: (k > 0).then_some(Time(k)),
        },
        Begun {
            era,
            head,
            count: k,
        },
        Counted {
            era,
            head,
            count: k,
        },
    )
}

/// Returns what the harness judged of `answers` after step `k`, at era 1.
fn judged(answers: Carried, k: u64) -> Result<Carried, String> {
    match pin!(carried(&Answers(answers), Era(1), k)).poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(judged) => judged,
        Poll::Pending => Err("the answers are given at once".to_owned()),
    }
}

/// What a right store gives back of what the steps carried is held, and is what the harness counts
/// as read.
///
/// Scenario: what a right store gives back after no step and after the third, judged by the harness
/// as after a kill (§9, clause 2). What varies is the step.
///
/// Expected behavior:
/// - each is held, and the harness gives back the three reads it was given.
#[test]
fn what_a_right_store_gives_back_of_what_the_steps_carried_is_held() {
    for k in [0, 3] {
        assert_eq!(judged(right(k), k), Ok(right(k)), "step {k}");
    }
}

/// One fault of what a store gives back.
type Fault = fn(&mut Carried);

/// What a wrong store gives back of what the steps carried is broken, read by read.
///
/// Scenario: what a right store gives back after the third step, with one thing wrong in each case:
/// an item short, an item too many, two items in each other's place, another fact served, the work
/// of the second step, of the fourth, or none, a hold begun too few or too many, a count too few or too
/// many, and each read made
/// at another head or another era. What varies is the fault.
///
/// Expected behavior:
/// - each is broken, and says which read after the kill: what was served, the work, the holds
///   begun, or what counts.
#[test]
fn what_a_wrong_store_gives_back_of_what_the_steps_carried_is_broken() {
    let with = |wrong: Fault| {
        let mut answers = right(3);
        wrong(&mut answers);
        judged(answers, 3)
    };
    let faults: [(&str, Fault); 19] = [
        ("served", |all| drop(all.0.served.pop())),
        ("served", |all| all.0.served.push(served_by(4))),
        ("served", |all| all.0.served.swap(0, 1)),
        ("served", |all| all.0.served[2] = served_by(9)),
        ("served", |all| all.0.head = head_after(2)),
        ("served", |all| all.0.era = Era(2)),
        ("work", |all| all.1.at = Some(Time(2))),
        ("work", |all| all.1.at = Some(Time(4))),
        ("work", |all| all.1.at = None),
        ("work", |all| all.1.head = head_after(2)),
        ("work", |all| all.1.era = Era(2)),
        ("begun", |all| all.2.count = 2),
        ("begun", |all| all.2.count = 4),
        ("begun", |all| all.2.count = 0),
        ("begun", |all| all.2.head = head_after(2)),
        ("begun", |all| all.2.era = Era(2)),
        ("counts", |all| all.3.count = 2),
        ("counts", |all| all.3.count = 4),
        ("counts", |all| all.3.era = Era(2)),
    ];

    for (n, (read, wrong)) in faults.into_iter().enumerate() {
        let found = with(wrong).err().unwrap_or_default();
        let opens = match read {
            "served" => "after the kill the steps served ",
            "work" => "the last work, after the kill is ",
            "counts" => "what counts, after the kill is ",
            _ => "the holds begun, after the kill is ",
        };
        assert!(found.starts_with(opens), "fault {n}: {found:?}");
    }
}
