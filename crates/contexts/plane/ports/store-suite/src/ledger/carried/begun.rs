// SPDX-License-Identifier: Apache-2.0
//! The clause of the holds begun at a region: the facts ever keyed at exactly it, each once
//! (§3.3, rule 3; §9, clause 3).

use kernel::shape::ledger::{Bookmark, Name, Space};
use kernel::shape::seats::Region;
use store::{Begun, Era, Fact, Keys, Ledger, Step};

use super::{Clause, counted, one, seat_in};
use crate::calls::{commit, opened};
use crate::fixture::{EMPTY, at, author, entry, fact, space, step};
use crate::{Broken, Factory, Ran, judge};

/// Returns a fact keyed at the regions given.
fn at_regions(id: &str, regions: Vec<Region>) -> Fact {
    let keys = Keys {
        regions,
        ..Keys::default()
    };
    fact(id, id.as_bytes(), keys)
}

/// Returns a step of one entry on a head, writing the facts given.
fn writing(s: &Space, era: Era, on: Bookmark, name: &str, facts: Vec<Fact>) -> Step {
    let next = at(1, on.revision.0 + 1);
    step(
        s,
        era,
        on,
        vec![entry(next, 1, &author("p"), name, name.as_bytes())],
        facts,
    )
}

/// Holds that the facts ever keyed at exactly a region are counted each once, whatever later
/// steps key them by, with the era and the head the count was read at; that a prefix, an interval
/// and every seat of a role count apart from a seat inside them; and that a refused step counts
/// nothing (§3.3, rule 3).
///
/// In the space `a`, a first step keys `h1` at the seat `s`, `p1` at the prefix `s` of the same
/// role, `i1` at the interval of the type `room` from 2 up to 10, and `e1` at every seat of the
/// role. A second keys `h1` at `s` again; a third keys it at no region, as a hold that ended; a
/// fourth keys `h2` at `s`. A step on a moved head keys `h3` at `s` and is refused. In the space
/// `b`, a step keys `h1` at the same seat `s`. Then `s` counts 2 in `a` at the fourth step; the
/// prefix, the interval and every seat of the role 1 each; the interval from 2 up to 11, and the
/// seat `t`, never keyed, 0; and `s` counts 1 in `b`, at `b`'s head: a space's count is its own.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_facts_ever_keyed_at_a_region_are_counted_each_once<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::TheFactsEverKeyedAtARegionAreCountedEachOnce;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let s = seat_in(&a, "s");
            let role = Name("agent".to_owned());
            let prefix = Region::Prefix {
                space: a.clone(),
                role: role.clone(),
                prefix: Name("s".to_owned()),
            };
            let room = |to| Region::Interval {
                space: a.clone(),
                role: role.clone(),
                within: Name("room".to_owned()),
                from: 2,
                to,
            };
            let all = Region::All {
                space: a.clone(),
                role: role.clone(),
            };
            let first = vec![
                at_regions("h1", vec![one(&s)]),
                at_regions("p1", vec![prefix.clone()]),
                at_regions("i1", vec![room(10)]),
                at_regions("e1", vec![all.clone()]),
            ];
            judge::landed(
                &commit(&store, writing(&a, era, EMPTY, "one", first)).await,
                at(1, 1),
            )?;
            let again = vec![at_regions("h1", vec![one(&s)])];
            judge::landed(
                &commit(&store, writing(&a, era, at(1, 1), "two", again)).await,
                at(1, 2),
            )?;
            let ended = vec![at_regions("h1", Vec::new())];
            judge::landed(
                &commit(&store, writing(&a, era, at(1, 2), "three", ended)).await,
                at(1, 3),
            )?;
            let second = vec![at_regions("h2", vec![one(&s)])];
            judge::landed(
                &commit(&store, writing(&a, era, at(1, 3), "four", second)).await,
                at(1, 4),
            )?;
            let late = vec![at_regions("h3", vec![one(&s)])];
            judge::moved_head(
                &commit(&store, writing(&a, era, at(1, 3), "late", late)).await,
                at(1, 4),
            )?;
            let b = space("b");
            let bs = s.clone();
            let beside = vec![at_regions("h1", vec![one(&bs)])];
            judge::landed(
                &commit(&store, writing(&b, era, EMPTY, "b", beside)).await,
                at(1, 1),
            )?;

            let due = |head, count| Begun { era, head, count };
            let reads = [
                (&a, one(&s), due(at(1, 4), 2)),
                (&a, prefix, due(at(1, 4), 1)),
                (&a, room(10), due(at(1, 4), 1)),
                (&a, all, due(at(1, 4), 1)),
                (&a, room(11), due(at(1, 4), 0)),
                (&a, one(&seat_in(&a, "t")), due(at(1, 4), 0)),
                (&b, one(&bs), due(at(1, 1), 1)),
            ];
            for (in_space, region, read) in reads {
                let what = format!("the facts keyed at {region:?} in `{}`", in_space.0.0);
                judge::equal(&what, &counted(&store, in_space, &region).await?, &read)?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}
