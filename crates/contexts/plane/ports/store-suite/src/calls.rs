// SPDX-License-Identifier: Apache-2.0
//! The calls the clauses make again and again: a store opened on a new place with its era, a
//! read, the workload's steps committed, and entries read back or found missing by their ids.

use kernel::shape::ledger::{Bookmark, Space};
use store::{By, Era, Ledger, Read};

use crate::Factory;
use crate::factory::{answered, fresh};
use crate::fixture::{head_after, id, space, workload};
use crate::judge;

/// The id under which nothing is written: a read by it says the era and the head alone.
const NOTHING: &str = "nothing is written under this id";

/// Returns a new place, a handle on it, the space `a` that the clauses write, and the store's
/// era as a first read gives it.
pub(crate) async fn opened<F: Factory>(
    factory: &F,
) -> Result<(F::Place, F::Opened, Space, Era), String>
where
    F::Opened: Ledger,
{
    let (place, store) = fresh(factory).await?;
    let home = space("a");
    let era = head(&store, &home).await?.era;
    Ok((place, store, home, era))
}

/// Returns what a read found, or what the store answered in place of it.
pub(crate) async fn read<L: Ledger>(store: &L, space: &Space, by: By) -> Result<Read, String> {
    answered("read", store.read(space, by).await)
}

/// Returns a read that finds nothing, for the era and the head it was read at.
pub(crate) async fn head<L: Ledger>(store: &L, space: &Space) -> Result<Read, String> {
    read(store, space, By::Fact(id(NOTHING))).await
}

/// Commits workload steps `from` to `to`, each on the head of the one before, and returns the
/// head after the last; each must land at the head it is due at.
pub(crate) async fn steps<L: Ledger>(
    store: &L,
    space: &Space,
    era: Era,
    from: u64,
    to: u64,
) -> Result<Bookmark, String> {
    for k in from..=to {
        let answer = store.commit(workload(space, era, k)).await;
        judge::landed(&answer, head_after(k))?;
    }
    Ok(head_after(to))
}

/// Holds that every entry of workload steps `from` to `to` reads back by its id, as written.
pub(crate) async fn entries_read_back<L: Ledger>(
    store: &L,
    space: &Space,
    era: Era,
    from: u64,
    to: u64,
) -> Result<(), String> {
    for k in from..=to {
        for written in workload(space, era, k).entries {
            let found = read(store, space, By::Entry(written.id.clone())).await?;
            judge::rows(&found, &[(&written.id.0, &written.written)])?;
        }
    }
    Ok(())
}

/// Holds that nothing is written under any of the ids given.
pub(crate) async fn unwritten<L: Ledger, S: AsRef<str>>(
    store: &L,
    space: &Space,
    ids: &[S],
) -> Result<(), String> {
    for unwritten in ids {
        judge::rows(
            &read(store, space, By::Entry(id(unwritten.as_ref()))).await?,
            &[],
        )?;
    }
    Ok(())
}
