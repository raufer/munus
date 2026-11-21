// SPDX-License-Identifier: Apache-2.0
//! The clauses of the reads on the act's path: by id, by party and by overlap of regions. The
//! read by due time is the courier's, and is not held here.

use kernel::shape::ledger::Name;
use kernel::shape::parties::Party;
use kernel::shape::seats::{Region, Seat};
use store::{By, Fact, Keys, Ledger};

use super::Clause;
use crate::calls::{commit, found, found_at, opened};
use crate::fixture::{EMPTY, at, author, entry, fact, id, seat, space, step};
use crate::{Broken, Factory, Ran, judge};

/// Returns a fact found by the parties given.
fn naming(name: &str, written: &[u8], parties: Vec<Party>) -> Fact {
    let keys = Keys {
        parties,
        ..Keys::default()
    };
    fact(name, written, keys)
}

/// Holds that a read by id answers a fact at its last state, or every entry under the id, and
/// nothing for an id under which nothing is written.
///
/// Two authors each have an entry under one id, and a fact is moved by a second step; a read of
/// the fact gives its last state alone, a read of the entries gives both, an entry's id finds no
/// fact and a fact's id no entry, and an id under which nothing is written finds nothing, at the
/// head as it is.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_read_by_id_answers_the_fact_or_the_entries_under_it<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AReadByIdAnswersTheFactOrTheEntriesUnderIt;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let (p, q) = (author("p"), author("q"));
            let both = vec![
                entry(at(1, 1), 1, &p, "x", b"p's x"),
                entry(at(1, 2), 1, &q, "x", b"q's x"),
            ];
            let first = step(
                &s,
                era,
                EMPTY,
                both,
                vec![fact("f", b"one", Keys::default())],
            );
            judge::landed(&commit(&store, first).await, at(1, 2))?;
            let moved = vec![entry(at(1, 3), 1, &p, "m", b"m")];
            let second = step(
                &s,
                era,
                at(1, 2),
                moved,
                vec![fact("f", b"two", Keys::default())],
            );
            judge::landed(&commit(&store, second).await, at(1, 3))?;
            found_at(&store, &s, By::Fact(id("f")), &[("f", b"two")], at(1, 3)).await?;
            let x = [("x", b"p's x".as_slice()), ("x", b"q's x")];
            found(&store, &s, By::Entry(id("x")), &x).await?;
            found(&store, &s, By::Fact(id("x")), &[]).await?;
            found(&store, &s, By::Entry(id("f")), &[]).await?;
            found_at(&store, &s, By::Fact(id("nothing")), &[], at(1, 3)).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a read by party answers each fact whose envelope names the party, once.
///
/// Three facts name two parties, one of them both; a read by each party finds its facts once,
/// and a third party finds none. A second step moves the fact that named both to name one, and
/// moves a fact onto a party it did not name: the first no longer finds what left it, and finds
/// what came to it.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_read_by_party_answers_the_facts_that_name_it<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AReadByPartyAnswersTheFactsThatNameIt;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let [one, two, three] = ["one", "two", "three"].map(|point| Party::Seat(seat(point)));
            let p = author("p");
            let facts = vec![
                naming("f1", b"f1", vec![one.clone()]),
                naming("f2", b"f2", vec![one.clone(), two.clone()]),
                naming("f3", b"f3", vec![two.clone()]),
            ];
            let first = step(
                &s,
                era,
                EMPTY,
                vec![entry(at(1, 1), 1, &p, "a", b"a")],
                facts,
            );
            judge::landed(&commit(&store, first).await, at(1, 1))?;
            let by = |party: &Party| By::Party(party.clone());
            found(&store, &s, by(&one), &[("f1", b"f1"), ("f2", b"f2")]).await?;
            found(&store, &s, by(&two), &[("f2", b"f2"), ("f3", b"f3")]).await?;
            found(&store, &s, by(&three), &[]).await?;
            let moved = vec![
                naming("f2", b"f2 moved", vec![two.clone()]),
                naming("f3", b"f3 moved", vec![two.clone(), one.clone()]),
            ];
            let made = vec![entry(at(1, 2), 1, &p, "b", b"b")];
            judge::landed(
                &commit(&store, step(&s, era, at(1, 1), made, moved)).await,
                at(1, 2),
            )?;
            found(&store, &s, by(&one), &[("f1", b"f1"), ("f3", b"f3 moved")]).await?;
            found(
                &store,
                &s,
                by(&two),
                &[("f2", b"f2 moved"), ("f3", b"f3 moved")],
            )
            .await?;
            found(&store, &s, by(&three), &[]).await?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a read by region answers each fact whose regions overlap it: a seat and every
/// seat of its role overlap, another role or another space does not.
///
/// Four holds cover a seat of the role `lock`, every seat of `lock`, every seat of another
/// role, and the seat of `lock` at the same point in another space. A read by the seat finds the
/// first two, and so does a read by every seat of `lock`; a read by every seat of the other role
/// finds the third; a read by the seat in the other space finds the fourth; a read by another
/// seat of `lock` finds the second alone. What overlaps for a prefix or an interval of seats
/// depends on how a role matches its regions (§3.1), which the port does not carry, so neither
/// is held yet.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_read_by_region_answers_the_facts_whose_regions_overlap<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AReadByRegionAnswersTheFactsWhoseRegionsOverlap;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let lock = |home: &str, point: &str| Seat {
                space: space(home),
                role: Name("lock".to_owned()),
                point: Name(point.to_owned()),
            };
            let every = |role: &str| Region::All {
                space: space("a"),
                role: Name(role.to_owned()),
            };
            let covering = |name: &str, region: Region| {
                let keys = Keys {
                    regions: vec![region],
                    ..Keys::default()
                };
                fact(name, name.as_bytes(), keys)
            };
            let holds = vec![
                covering("h1", Region::Seat(lock("a", "x"))),
                covering("h2", every("lock")),
                covering("h3", every("other")),
                covering("h4", Region::Seat(lock("b", "x"))),
            ];
            let made = vec![entry(at(1, 1), 1, &author("p"), "a", b"a")];
            judge::landed(
                &commit(&store, step(&s, era, EMPTY, made, holds)).await,
                at(1, 1),
            )?;
            let by = |region: Region| By::Region(region);
            let first_two = [("h1", b"h1".as_slice()), ("h2", b"h2")];
            found(&store, &s, by(Region::Seat(lock("a", "x"))), &first_two).await?;
            found(&store, &s, by(every("lock")), &first_two).await?;
            found(&store, &s, by(every("other")), &[("h3", b"h3")]).await?;
            found(
                &store,
                &s,
                by(Region::Seat(lock("b", "x"))),
                &[("h4", b"h4")],
            )
            .await?;
            found(
                &store,
                &s,
                by(Region::Seat(lock("a", "y"))),
                &[("h2", b"h2")],
            )
            .await?;
            Ok(Ran::Held)
        }
        .await,
    )
}
