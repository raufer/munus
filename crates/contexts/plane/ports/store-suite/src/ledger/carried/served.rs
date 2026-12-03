// SPDX-License-Identifier: Apache-2.0
//! The clause of what a step serves to each seat's head (§4.6).

use kernel::shape::turn::Item;
use store::{Given, Ledger};

use super::{Clause, given, seat_in, served};
use crate::calls::{commit, opened};
use crate::fixture::{EMPTY, at, author, entry, space, step};
use crate::{Broken, Factory, Ran, judge};

/// Holds that what the steps of a space serve to a seat's head reads back, every item in the
/// order served, with the era and the head it was read at, and that a refused step serves nothing
/// (§4.6).
///
/// In the space `a`, a first step serves a task to `s1`, a task to `s2` and a joined message to
/// `s1`, in that order; a second serves an ending to `s1`; a third, on a head that has moved,
/// serves an ending to `s2` and is refused. In the space `b`, a step serves a task to the same seat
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
            let p = author("p");
            let mut first = step(
                &a,
                era,
                EMPTY,
                vec![entry(at(1, 1), 1, &p, "one", b"one")],
                vec![],
            );
            first.heads = vec![
                served(&s1, Item::Task, "t1"),
                served(&s2, Item::Task, "t2"),
                served(&s1, Item::Joined, "m1"),
            ];
            judge::landed(&commit(&store, first).await, at(1, 1))?;
            let mut second = step(
                &a,
                era,
                at(1, 1),
                vec![entry(at(1, 2), 2, &p, "two", b"two")],
                vec![],
            );
            second.heads = vec![served(&s1, Item::Ending, "t1")];
            judge::landed(&commit(&store, second).await, at(1, 2))?;
            let mut late = step(
                &a,
                era,
                at(1, 1),
                vec![entry(at(1, 2), 3, &p, "late", b"late")],
                vec![],
            );
            late.heads = vec![served(&s2, Item::Ending, "t2")];
            judge::moved_head(&commit(&store, late).await, at(1, 2))?;
            let b1 = s1.clone();
            let mut beside = step(
                &b,
                era,
                EMPTY,
                vec![entry(at(1, 1), 1, &p, "b", b"b")],
                vec![],
            );
            beside.heads = vec![served(&b1, Item::Task, "tb")];
            judge::landed(&commit(&store, beside).await, at(1, 1))?;

            let due = |head, items| Given {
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
