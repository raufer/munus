// SPDX-License-Identifier: Apache-2.0
//! The clauses of a follower that keeps up: fed beside a writer, every entry once and in order,
//! and its cursor kept.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use kernel::shape::ledger::{Bookmark, Name, Space};
use store::{Era, Error, Fed, Followers, Ledger};

use super::{Clause, feed};
use crate::calls::{fed_whole, head_is, opened, steps};
use crate::factory::{Attended, again, answered, give_way};
use crate::fixture::{EMPTY, at, entries_of, fed_of, space};
use crate::{Broken, Factory, Ran, judge};

/// How many entries a follower asks for in each page.
const PAGE: usize = 5;

/// Holds that a follower beside a writer is served every entry once, in order, and nothing is
/// visible behind one already served (§9, clause 2).
///
/// One writer commits sixty workload steps while a follower, on a handle of its own, pages the
/// feed five entries at a time from its last cursor; after each commit the writer waits until
/// the follower has paged once more. No page says the cursor is too old or gives an entry out of
/// order; once the writer has ended the follower pages to the head; and what it was served,
/// joined, is every entry committed, once, in order, byte for byte.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_feed_beside_a_writer_serves_every_entry_once_in_order<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers,
{
    const STEPS: u64 = 60;
    let clause = Clause::TheFeedBesideAWriterServesEveryEntryOnceInOrder;
    clause.judged(
        async {
            let (place, writer, s, era) = opened(factory).await?;
            let follower = again(factory, &place).await?;
            let stopped = Arc::new(AtomicBool::new(false));
            let attended = Arc::new(Attended::new(1, factory.patience()));
            let (counted, writer_stopped) = (Arc::clone(&attended), Arc::clone(&stopped));
            let fed = s.clone();
            let following = factory.apart(async move {
                let served = follows(&follower, &fed, &writer_stopped, &counted)
                    .await
                    .map_err(|found| format!("the follower beside the writer: {found}"));
                counted.stop(0);
                served
            });
            let written = s.clone();
            let wrote = factory.apart(async move {
                let wrote = writes(&writer, &written, era, STEPS, &attended).await;
                stopped.store(true, Ordering::SeqCst);
                wrote
            });
            wrote.await?;
            let served = following.await?;
            let due = fed_of(&entries_of(&s, era, 1, STEPS));
            judge::fed(
                "what the follower was served beside the writer",
                &served,
                &due,
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Commits workload steps 1 to `last`, and waits after each until the follower has paged once
/// more.
async fn writes<L: Ledger>(
    writer: &L,
    s: &Space,
    era: Era,
    last: u64,
    attended: &Attended,
) -> Result<(), String> {
    for k in 1..=last {
        let before = attended.counts();
        steps(writer, s, era, k, k).await?;
        attended.after(&before, k).await?;
    }
    Ok(())
}

/// Pages the feed from the empty cursor until the writer has stopped and a page gives nothing,
/// judging each page and counting it; returns what it was served.
async fn follows<S: Followers>(
    follower: &S,
    s: &Space,
    stopped: &AtomicBool,
    attended: &Attended,
) -> Result<Vec<Fed>, String> {
    let what = "the feed beside a writer";
    let (mut after, mut served) = (EMPTY, Vec::new());
    loop {
        let last = stopped.load(Ordering::SeqCst);
        let page = judge::page(what, feed(follower, s, after, PAGE).await?, after, PAGE)?;
        attended.read(0);
        match page.last() {
            Some(fed) => after = fed.at,
            None if last => return Ok(served),
            None => {}
        }
        served.extend(page);
        give_way().await;
    }
}

/// Holds that a follower's cursor is kept in place of the one before, whatever it is, for each
/// follower and each space, the empty cursor among them, that one past 2^63 is refused whole, and
/// that it takes no revision.
///
/// Before any is saved, a follower has none. One saved is read back, on its handle and on
/// another; an earlier one saved after it takes its place, and so does one that names no entry.
/// Then a second follower in the same space, and the first follower in another space, each save
/// a cursor of their own, and the first saves again in the first space: each of the three reads
/// back its own. A third follower saves the empty cursor and reads it back as the empty cursor,
/// not as none. A cursor whose generation or revision is 2^63 is refused as `too_large`, and the
/// one before reads still. A follower that saved nothing, and a follower in a space where it
/// saved nothing, have none. The head, and the whole feed, read as they did before any was saved.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_follower_s_cursor_is_saved_and_read_back<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers,
{
    const PAST: u64 = 1 << 63;
    let clause = Clause::AFollowerSCursorIsSavedAndReadBack;
    clause.judged(
        async {
            let (place, store, a, era) = opened(factory).await?;
            let other = again(factory, &place).await?;
            let head = steps(&store, &a, era, 1, 3).await?;
            let before = fed_whole(&store, &a, 100).await?;
            let b = space("b");
            let [one, two, three, four] =
                ["one", "two", "three", "four"].map(|name| Name(name.to_owned()));
            let none = cursor(&store, &one, &a).await?;
            judge::equal("the cursor of `one` in `a`, never saved", &none, &None)?;
            for saved in [at(1, 3), at(1, 1), at(9, 999)] {
                answered("save", store.save(&one, &a, saved).await)?;
                for handle in [&store, &other] {
                    let found = cursor(handle, &one, &a).await?;
                    let what = format!(
                        "the cursor of `one` in `a` after {} was saved",
                        judge::shown(saved)
                    );
                    judge::equal(&what, &found, &Some(saved))?;
                }
            }
            let each = [
                (&two, &a, at(1, 2), "of `two` in `a`"),
                (&one, &b, at(4, 4), "of `one` in `b`"),
                (&one, &a, at(2, 7), "of `one` in `a`, saved again"),
                (&three, &a, EMPTY, "of `three` in `a`, the empty cursor"),
            ];
            for (follower, s, saved, _) in each {
                answered("save", store.save(follower, s, saved).await)?;
            }
            for past in [at(PAST, 1), at(1, PAST)] {
                let refused = store.save(&one, &a, past).await;
                let what = format!("a save of {}", judge::shown(past));
                judge::equal(&what, &refused, &Err(Error::TooLarge))?;
            }
            for (follower, s, saved, which) in each {
                let found = cursor(&other, follower, s).await?;
                judge::equal(&format!("the cursor {which}"), &found, &Some(saved))?;
            }
            let elsewhere = [
                (&four, &a, "of `four` in `a`"),
                (&two, &b, "of `two` in `b`"),
            ];
            for (follower, s, which) in elsewhere {
                let found = cursor(&store, follower, s).await?;
                judge::equal(&format!("the cursor {which}"), &found, &None)?;
            }
            head_is(&store, &a, head).await?;
            let after = fed_whole(&store, &a, 100).await?;
            judge::fed(
                "the feed of `a` after the cursors were saved",
                &after,
                &before,
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Returns a follower's cursor, or what the store answered in place of it.
async fn cursor<S: Followers>(
    store: &S,
    follower: &Name,
    s: &Space,
) -> Result<Option<Bookmark>, String> {
    answered("cursor", store.cursor(follower, s).await)
}
