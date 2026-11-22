// SPDX-License-Identifier: Apache-2.0
//! The proof of the anchor's clauses: every one breaks under its own name against an anchor that
//! has built nothing, and holds on the anchor in memory, which is the port's own and no fake.

use std::future::ready as answer;
use std::sync::Arc;

use munus_store_suite::{Factory, anchor};
use store::{Advance, Anchor, Anchored, Capability, Checkpoint, Error, MemoryAnchor, Store};

use crate::ready;
use crate::unbuilt::Unbuilt;

/// Places of anchors in memory: each place is one anchor, and a handle on it shares it.
struct Memories;

/// A handle on an anchor in memory, which shares it with every other handle on its place.
struct Shared(Arc<MemoryAnchor>);

impl Anchor for Shared {
    fn read(&self) -> impl Future<Output = Result<Anchored, Error>> + Send {
        self.0.read()
    }

    fn advance(&self, to: Advance) -> impl Future<Output = Result<Anchored, Error>> + Send {
        self.0.advance(to)
    }

    fn record(
        &self,
        checkpoint: Checkpoint,
    ) -> impl Future<Output = Result<Anchored, Error>> + Send {
        self.0.record(checkpoint)
    }
}

impl Store for Shared {
    fn lacks(&self) -> &[Capability] {
        self.0.lacks()
    }
}

impl Factory for Memories {
    type Place = Arc<MemoryAnchor>;
    type Opened = Shared;

    fn place(&self) -> impl Future<Output = Result<Self::Place, Error>> + Send {
        answer(Ok(Arc::new(MemoryAnchor::new())))
    }

    fn open(&self, place: &Self::Place) -> impl Future<Output = Result<Shared, Error>> + Send {
        answer(Ok(Shared(Arc::clone(place))))
    }

    fn apart<T, W>(&self, work: W) -> impl Future<Output = T> + Send
    where
        T: Send + 'static,
        W: Future<Output = T> + Send + 'static,
    {
        work
    }
}

/// Every clause of the anchor breaks under its own name and sentence against an anchor that has
/// built nothing.
///
/// Scenario: a factory whose every handle answers each call of the anchor as not built, run through
/// the group whole and through each member of its closed sum of clauses alone.
///
/// Expected behavior:
/// - run whole, no clause holds and none is left unrun, and each of the four breaks, in its order,
///   saying that a call answered `not_built`;
/// - run alone, each breaks under its member's name and the sentence it holds;
/// - the four names are each distinct.
#[test]
fn every_clause_of_the_anchor_breaks_on_an_anchor_that_has_built_nothing() {
    let factory = Unbuilt::lacking(&[]);

    let run = ready(anchor::every(&factory));
    let alone: Vec<_> = anchor::Clause::ALL
        .iter()
        .map(|clause| (*clause, ready(anchor::run(*clause, &factory))))
        .collect();

    assert_eq!(run.held(), Vec::<&str>::new());
    assert_eq!(run.lacked(), Vec::new());
    let names: Vec<&str> = anchor::Clause::ALL
        .iter()
        .map(|clause| clause.name())
        .collect();
    let broken = run.broken();
    assert_eq!(
        broken
            .iter()
            .map(|broken| broken.clause)
            .collect::<Vec<_>>(),
        names
    );
    assert!(
        broken
            .iter()
            .all(|broken| broken.found.ends_with("answered `not_built`")),
        "{run}"
    );
    for (clause, ran) in &alone {
        let broken = ran.as_ref().map_err(|broken| (broken.clause, broken.holds));
        assert_eq!(broken, Err((clause.name(), clause.holds())));
    }
    let mut distinct = names.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), 4);
}

/// Every clause of the anchor holds on the anchor in memory.
///
/// Scenario: places of anchors in memory, each one `MemoryAnchor` shared by every handle opened on
/// it, run through the group whole: a new anchor, the rule's cases answered and kept, what reads
/// back on another handle, and a number not below 2^63.
///
/// Expected behavior:
/// - no clause breaks;
/// - no clause is left unrun, though the anchor in memory lacks every capability, since none of the
///   four needs one.
#[test]
fn every_clause_of_the_anchor_holds_on_the_anchor_in_memory() {
    let run = ready(anchor::every(&Memories));

    assert!(run.broken().is_empty(), "{run}");
    assert_eq!(run.lacked(), [], "{run}");
}
