// SPDX-License-Identifier: Apache-2.0
//! The clause of a place lost and restored into a new one, which goes on past the highest
//! revision issued that the plane keeps in its anchor (§1.1).

use kernel::shape::ledger::{Revision, Space};
use store::{Advance, Anchor, Capability, Era, Followers, Ledger, MemoryAnchor, Operator};

use super::bytes::{Kept, ODD};
use super::{Clause, after, backed, backup, restore};
use crate::calls::{commit, opened, steps};
use crate::factory::answered;
use crate::fixture::{at, author, entry, fed_of, head_after, step};
use crate::followers::feed;
use crate::judge;
use crate::{Broken, Factory, Ran};

/// How far ahead the plane reserves revisions in its anchor, as this clause's plane does.
const BLOCK: u64 = 16;

/// Commits workload steps `from` to `to` in `a`, as the plane does: before a step would land past
/// the highest revision issued that the anchor holds, it advances it a block past that step.
async fn reserved<L: Ledger>(
    (store, anchor): (&L, &MemoryAnchor),
    (a, era): (&Space, Era),
    from: u64,
    to: u64,
) -> Result<(), String> {
    for k in from..=to {
        let last = head_after(k).revision;
        let held = answered("read", anchor.read().await)?;
        if held.issued.get(a).is_none_or(|issued| last > *issued) {
            let issued = vec![(a.clone(), Revision(last.0 + BLOCK))];
            let ahead = Advance {
                issued,
                ..Advance::default()
            };
            answered("advance", anchor.advance(ahead).await)?;
        }
        steps(store, a, era, k, k).await?;
    }
    Ok(())
}

/// Holds that a place lost after its backup and restored into a new one goes on past the highest
/// revision issued that the plane keeps in its anchor: a step at the next generation and a
/// revision past it lands, the feed gives it, and the step after it lands next (§1.1).
///
/// The plane reserves revisions in its anchor a block ahead, advancing the highest revision issued
/// past a step before it lets the step land past it: so the anchor holds a revision at or past
/// every revision a step has landed at. Ten workload steps land so in one place, which is backed
/// up after the fifth and then lost. A new place takes the backup at the era after its own, and
/// gives the fifth step's head. The plane's entry of the restore, at the next generation and one
/// past the anchor's highest revision issued, at the time of the last entry the lost place held,
/// is past every revision the lost place issued and lands on the restored head; the feed from that
/// head gives it alone. The entry after it lands next, and the feed from the first gives it alone.
/// It is not run on a store that lacks a backup.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_lost_place_restored_into_a_new_one_goes_on_past_the_highest_revision_issued<
    F: Factory,
>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers + Operator,
{
    let clause = Clause::ALostPlaceRestoredIntoANewOneGoesOnPastTheHighestRevisionIssued;
    clause.judged(
        async {
            let Some((_lost_place, lost, a, era)) = backed(factory).await? else {
                return Ok(Ran::Lacked(Capability::Backup));
            };
            let anchor = MemoryAnchor::new();
            reserved((&lost, &anchor), (&a, era), 1, 5).await?;
            let mut kept = Kept::default();
            backup(&lost, &mut kept).await?;
            reserved((&lost, &anchor), (&a, era), 6, 10).await?;
            let (_place, store, _, into_era) = opened(factory).await?;
            let begun = after(into_era);
            let restored = restore(&store, &mut kept.cut(ODD), begun).await?;
            let head = head_after(5);
            judge::heads(
                "the restore into a new place",
                &restored,
                &[(a.clone(), head)],
            )?;
            let anchored = answered("read", anchor.read().await)?;
            let issued = anchored.issued.get(&a).copied().unwrap_or_default();
            let p = author("p");
            let own = entry(at(2, issued.0 + 1), 10, &p, "restore", b"restore");
            judge::equal(
                "whether the plane's entry is past every revision the lost place issued",
                &(own.at.revision > head_after(10).revision),
                &true,
            )?;
            let first = step(&a, begun, head, vec![own.clone()], Vec::new());
            judge::landed(&commit(&store, first).await, own.at)?;
            let what = "the feed from the restored head";
            let fed = judge::page(what, feed(&store, &a, head, 10).await?, head, 10)?;
            judge::fed(what, &fed, &fed_of(std::slice::from_ref(&own)))?;
            let next = entry(at(2, issued.0 + 2), 10, &p, "next", b"next");
            let second = step(&a, begun, own.at, vec![next.clone()], Vec::new());
            judge::landed(&commit(&store, second).await, next.at)?;
            let what = "the feed from the plane's entry";
            let fed = judge::page(what, feed(&store, &a, own.at, 10).await?, own.at, 10)?;
            judge::fed(what, &fed, &fed_of(std::slice::from_ref(&next)))?;
            Ok(Ran::Held)
        }
        .await,
    )
}
