// SPDX-License-Identifier: Apache-2.0
//! The clause of what a step serves to each seat's head (§4.6).

use kernel::shape::ledger::{Bookmark, Space};
use kernel::shape::turn::{Item, Served};
use store::{Era, Error, Ledger, SeatHead, Step};

use super::{Clause, given, seat_in, served};
use crate::calls::{commit, opened};
use crate::fixture::{EMPTY, at, author, entry, space, step};
use crate::{Broken, Factory, Ran, judge};

/// Returns a step of one entry on a head, serving the items given.
fn serving(s: &Space, era: Era, on: Bookmark, name: &str, items: Vec<Served>) -> Step {
    let next = at(1, on.revision.0 + 1);
    let made = vec![entry(next, 3, &author("p"), name, name.as_bytes())];
    let mut one = step(s, era, on, made, Vec::new());
    one.heads = items;
    one
}

/// Holds that what the steps of a space serve to a seat's head reads back, every item in the
/// order served, with the era and the head it was read at, and that a refused step serves nothing
/// (§4.6).
///
/// In the space `a`, a first step serves a task to `s1`, a task to `s2` and a joined message to
/// `s1`, in that order; a second serves an ending to `s1`; a third, on a head that has moved,
/// serves an ending to `s2` and is refused, and a fourth, under an id its author holds, serves a task
/// to `s3` and is refused. In the space `b`, a step serves a task to the same seat
/// `s1`. Then `s1` read in `a` gives its task, its joined message and its ending, in that order;
/// `s2` its task alone; `s3`, never served, nothing; and `s1` read in `b` the task `b`'s step
/// served alone, at `b`'s head: what a space's steps serve is read in that space alone.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn what_a_step_serves_reads_back_in_order_at_each_seat<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::WhatAStepServesReadsBackInOrderAtEachSeat;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let b = space("b");
            let (s1, s2, s3) = (seat_in(&a, "s1"), seat_in(&a, "s2"), seat_in(&a, "s3"));
            let first = vec![
                served(&s1, Item::Task, "t1"),
                served(&s2, Item::Task, "t2"),
                served(&s1, Item::Joined, "m1"),
            ];
            let first = serving(&a, era, EMPTY, "one", first);
            judge::landed(&commit(&store, first).await, at(1, 1))?;
            let second = vec![served(&s1, Item::Ending, "t1")];
            let second = serving(&a, era, at(1, 1), "two", second);
            judge::landed(&commit(&store, second).await, at(1, 2))?;
            let late = vec![served(&s2, Item::Ending, "t2")];
            let late = serving(&a, era, at(1, 1), "late", late);
            judge::moved_head(&commit(&store, late).await, at(1, 2))?;
            let twice = vec![served(&s3, Item::Task, "t3")];
            let twice = serving(&a, era, at(1, 2), "one", twice);
            judge::refused(&commit(&store, twice).await, Error::IdRecorded)?;
            let b1 = s1.clone();
            let beside = vec![served(&b1, Item::Task, "tb")];
            let beside = serving(&b, era, EMPTY, "b", beside);
            judge::landed(&commit(&store, beside).await, at(1, 1))?;

            let due = |head, items| SeatHead {
                era,
                head,
                served: items,
            };
            let at_s1 = vec![
                served(&s1, Item::Task, "t1"),
                served(&s1, Item::Joined, "m1"),
                served(&s1, Item::Ending, "t1"),
            ];
            let reads = [
                (&a, &s1, due(at(1, 2), at_s1)),
                (&a, &s2, due(at(1, 2), vec![served(&s2, Item::Task, "t2")])),
                (&a, &s3, due(at(1, 2), Vec::new())),
                (&b, &b1, due(at(1, 1), vec![served(&b1, Item::Task, "tb")])),
            ];
            for (in_space, seat, read) in reads {
                let what = format!("what `{}` was served in `{}`", seat.point.0, in_space.0.0);
                judge::equal(&what, &given(&store, in_space, seat).await?, &read)?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}
