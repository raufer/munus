// SPDX-License-Identifier: Apache-2.0
//! The clauses of followers: the feed of a space's entries after a cursor, in revision order and
//! byte for byte, the one answer that a cursor is too old, a follower beside a writer, and a
//! follower's cursor kept (§9, clause 2).
//!
//! The feed is the one call that reads a whole ledger in its order and an entry's content, so
//! these clauses hold what the step's group could not: that what was committed reads back
//! whole, in order, with its content.
//!
//! | Module | Its clauses |
//! |---|---|
//! | `following` | a follower beside a writer, a follower's cursor |

mod following;

pub use following::{
    a_follower_s_cursor_is_saved_and_read_back,
    the_feed_beside_a_writer_serves_every_entry_once_in_order,
};

use kernel::shape::ledger::{Bookmark, Space};
use store::{Feed, Followers, Ledger};

use crate::calls::{commit, fed_whole, opened, steps};
use crate::factory::{again, answered};
use crate::fixture::{EMPTY, at, author, entries_of, entry, fed_of, space, step};
use crate::{Broken, Factory, Ran, Run, judge};

/// Names each clause of followers, as its function is named.
///
/// # Examples
///
/// ```
/// use munus_store_suite::followers::Clause;
///
/// assert_eq!(Clause::ALL.len(), 5);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// [`the_feed_gives_a_space_s_entries_after_a_cursor_in_revision_order`].
    TheFeedGivesASpaceSEntriesAfterACursorInRevisionOrder,
    /// [`the_feed_reads_content_back_byte_for_byte`].
    TheFeedReadsContentBackByteForByte,
    /// [`a_cursor_that_names_no_entry_is_too_old`].
    ACursorThatNamesNoEntryIsTooOld,
    /// [`the_feed_beside_a_writer_serves_every_entry_once_in_order`].
    TheFeedBesideAWriterServesEveryEntryOnceInOrder,
    /// [`a_follower_s_cursor_is_saved_and_read_back`].
    AFollowerSCursorIsSavedAndReadBack,
}

impl Clause {
    /// Every member, in the order the clauses run.
    pub const ALL: &'static [Self] = &[
        Self::TheFeedGivesASpaceSEntriesAfterACursorInRevisionOrder,
        Self::TheFeedReadsContentBackByteForByte,
        Self::ACursorThatNamesNoEntryIsTooOld,
        Self::TheFeedBesideAWriterServesEveryEntryOnceInOrder,
        Self::AFollowerSCursorIsSavedAndReadBack,
    ];

    /// Returns the clause's name, which is its function's.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TheFeedGivesASpaceSEntriesAfterACursorInRevisionOrder => {
                "the_feed_gives_a_space_s_entries_after_a_cursor_in_revision_order"
            }
            Self::TheFeedReadsContentBackByteForByte => "the_feed_reads_content_back_byte_for_byte",
            Self::ACursorThatNamesNoEntryIsTooOld => "a_cursor_that_names_no_entry_is_too_old",
            Self::TheFeedBesideAWriterServesEveryEntryOnceInOrder => {
                "the_feed_beside_a_writer_serves_every_entry_once_in_order"
            }
            Self::AFollowerSCursorIsSavedAndReadBack => {
                "a_follower_s_cursor_is_saved_and_read_back"
            }
        }
    }

    /// Returns the sentence the clause holds.
    #[must_use]
    pub const fn holds(self) -> &'static str {
        match self {
            Self::TheFeedGivesASpaceSEntriesAfterACursorInRevisionOrder => {
                "the feed gives a space's entries after a cursor, in revision order, at most the \
                 limit, and none only at the head (§9, clause 2)"
            }
            Self::TheFeedReadsContentBackByteForByte => {
                "the feed gives back what the plane wrote of each entry and its content, byte for \
                 byte (§9, clause 10)"
            }
            Self::ACursorThatNamesNoEntryIsTooOld => {
                "a cursor that is not the empty cursor and names no entry of the space is too \
                 old, and one that is or names one is not"
            }
            Self::TheFeedBesideAWriterServesEveryEntryOnceInOrder => {
                "a follower beside a writer is served every entry once, in order, and nothing is \
                 visible behind one already served (§9, clause 2)"
            }
            Self::AFollowerSCursorIsSavedAndReadBack => {
                "a follower's cursor is kept in place of the one before, whatever it is, the \
                 empty cursor among them, for each follower and each space, one past 2^63 is \
                 refused whole, and it takes no revision"
            }
        }
    }

    // jscpd:ignore-start: every group judges a clause and runs it by its member in the same words
    /// Returns how the clause went, from what its body found.
    fn judged(self, found: Result<Ran, String>) -> Result<Ran, Broken> {
        crate::ran::judged(self.name(), self.holds(), found)
    }
}

/// Runs one clause of followers on the stores the factory makes.
///
/// # Errors
///
/// [`Broken`] when the store does not hold the clause.
// jscpd:ignore-end
pub async fn run<F: Factory>(clause: Clause, factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers,
{
    match clause {
        Clause::TheFeedGivesASpaceSEntriesAfterACursorInRevisionOrder => {
            the_feed_gives_a_space_s_entries_after_a_cursor_in_revision_order(factory).await
        }
        Clause::TheFeedReadsContentBackByteForByte => {
            the_feed_reads_content_back_byte_for_byte(factory).await
        }
        Clause::ACursorThatNamesNoEntryIsTooOld => {
            a_cursor_that_names_no_entry_is_too_old(factory).await
        }
        Clause::TheFeedBesideAWriterServesEveryEntryOnceInOrder => {
            the_feed_beside_a_writer_serves_every_entry_once_in_order(factory).await
        }
        Clause::AFollowerSCursorIsSavedAndReadBack => {
            a_follower_s_cursor_is_saved_and_read_back(factory).await
        }
    }
}

/// Runs every clause of followers, in the order of [`Clause::ALL`], on the stores the factory
/// makes.
pub async fn every<F: Factory>(factory: &F) -> Run
where
    F::Opened: Ledger + Followers,
{
    let mut ran = Run::default();
    for clause in Clause::ALL {
        ran.push(clause.name(), run(*clause, factory).await);
    }
    ran
}

/// Returns what a feed answered, or what the store answered in place of it.
pub(crate) async fn feed<S: Followers>(
    store: &S,
    space: &Space,
    after: Bookmark,
    limit: usize,
) -> Result<Feed, String> {
    answered("feed", store.feed(space, after, limit).await)
}

/// Returns one page of a feed, judged.
async fn page<S: Followers>(
    store: &S,
    space: &Space,
    after: Bookmark,
    limit: usize,
) -> Result<Vec<store::Fed>, String> {
    let what = format!("the feed of `{}`", space.0.0);
    judge::page(&what, feed(store, space, after, limit).await?, after, limit)
}

/// Holds that the feed gives a space's entries after a cursor, in revision order, at most the
/// limit, and none only at the head (§9, clause 2).
///
/// Thirty workload steps in one space, with five in another between them, and then two entries
/// at a later generation, are fed from the empty cursor in one page, and again in pages of seven:
/// both give every entry of the space in its order, at its bookmark, as written, and no page is
/// longer than its limit or empty before the head. From an entry in the middle the feed gives the
/// rest; at the head, none. The other space feeds its own five steps, and a space with no entry
/// none.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_feed_gives_a_space_s_entries_after_a_cursor_in_revision_order<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers,
{
    const STEPS: u64 = 30;
    const MIDDLE: usize = 40;
    let clause = Clause::TheFeedGivesASpaceSEntriesAfterACursorInRevisionOrder;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let b = space("b");
            steps(&store, &a, era, 1, 10).await?;
            steps(&store, &b, era, 1, 5).await?;
            let last = steps(&store, &a, era, 11, STEPS).await?;
            let p = author("p");
            let later = vec![
                entry(at(2, last.revision.0 + 5), STEPS, &p, "later", b"later"),
                entry(at(2, last.revision.0 + 6), STEPS, &p, "last", b"last"),
            ];
            let head = at(2, last.revision.0 + 6);
            let jump = step(&a, era, last, later.clone(), Vec::new());
            judge::landed(&commit(&store, jump).await, head)?;
            let mut written = entries_of(&a, era, 1, STEPS);
            written.extend(later);
            let due = fed_of(&written);
            let whole = page(&store, &a, EMPTY, 1000).await?;
            judge::fed("the feed of `a` from the empty cursor", &whole, &due)?;
            let paged = fed_whole(&store, &a, 7).await?;
            judge::fed("the feed of `a` in pages of 7", &paged, &due)?;
            let middle = due.get(MIDDLE).map_or(EMPTY, |fed| fed.at);
            let rest = page(&store, &a, middle, 1000).await?;
            let after = due.get(MIDDLE + 1..).unwrap_or_default();
            judge::fed("the feed of `a` from its middle", &rest, after)?;
            let none = page(&store, &a, head, 1000).await?;
            judge::fed("the feed of `a` at its head", &none, &[])?;
            let others = fed_of(&entries_of(&b, era, 1, 5));
            judge::fed(
                "the feed of `b`",
                &fed_whole(&store, &b, 1000).await?,
                &others,
            )?;
            let empty = fed_whole(&store, &space("c"), 1000).await?;
            judge::fed("the feed of `c`", &empty, &[])?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that the feed gives back what the plane wrote of each entry and its content, byte for
/// byte (§9, clause 10).
///
/// One step writes four entries: what was written of them and their content are every byte
/// value, none, a mebibyte of one value, and a mebibyte of another, in different pairs. The feed
/// from the empty cursor gives each back as committed, on the handle that wrote it and on
/// another.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn the_feed_reads_content_back_byte_for_byte<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers,
{
    let clause = Clause::TheFeedReadsContentBackByteForByte;
    clause.judged(
        async {
            let (place, store, a, era) = opened(factory).await?;
            let every: Vec<u8> = (0..=u8::MAX).collect();
            let backwards: Vec<u8> = every.iter().rev().copied().collect();
            let (large, other) = (vec![0x5A_u8; 1 << 20], vec![0xC3_u8; 1 << 20]);
            let pairs: [(&[u8], &[u8]); 4] = [
                (&every, &backwards),
                (&[], &[]),
                (&large, &other),
                (b"w", &every),
            ];
            let p = author("p");
            let mut made = Vec::new();
            for (n, (written, content)) in (1_u64..).zip(pairs) {
                let mut kept = entry(at(1, n), 1, &p, &format!("c{n}"), written);
                kept.content = content.to_vec();
                made.push(kept);
            }
            let both = step(&a, era, EMPTY, made.clone(), Vec::new());
            judge::landed(&commit(&store, both).await, at(1, 4))?;
            let other_handle = again(factory, &place).await?;
            for handle in [&store, &other_handle] {
                let fed = page(handle, &a, EMPTY, 10).await?;
                judge::fed(
                    "the feed of `a` from the empty cursor",
                    &fed,
                    &fed_of(&made),
                )?;
            }
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a cursor that is not the empty cursor and names no entry of the space is too old,
/// and one that is or names one is not.
///
/// Three workload steps and an entry at a later generation are written in one space, one step in
/// another. In the first, a cursor past the head, one inside the jump to the later generation, one
/// at the next revision of the earlier generation, one at revision 0 of generation 1, and two at
/// an entry's revision under the other generation (generation 2 at the second entry's revision,
/// generation 1 at the later entry's) are each too old, since a bookmark names an entry by both
/// numbers; the empty cursor gives every entry, the head none, and an entry's own bookmark the
/// entries after it. In the other space, a cursor of an entry of the first that it does not
/// hold is too old, and so is the bookmark of the first space's later entry.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_cursor_that_names_no_entry_is_too_old<F: Factory>(factory: &F) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Followers,
{
    let clause = Clause::ACursorThatNamesNoEntryIsTooOld;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let b = space("b");
            let third = steps(&store, &a, era, 1, 3).await?;
            let end = third.revision.0;
            let later = entry(at(2, end + 5), 3, &author("p"), "later", b"later");
            let jump = step(&a, era, third, vec![later.clone()], Vec::new());
            judge::landed(&commit(&store, jump).await, later.at)?;
            steps(&store, &b, era, 1, 1).await?;
            let named = [
                at(2, end + 6),
                at(2, end + 2),
                at(1, end + 1),
                at(1, 0),
                at(2, 2),
                at(1, end + 5),
            ];
            for (s, cursor) in named
                .into_iter()
                .map(|cursor| (&a, cursor))
                .chain([(&b, at(1, 5)), (&b, later.at)])
            {
                let what = format!("the feed of `{}`", s.0.0);
                judge::too_old(&what, &feed(&store, s, cursor, 10).await?, cursor)?;
            }
            let mut written = entries_of(&a, era, 1, 3);
            written.push(later.clone());
            let due = fed_of(&written);
            let whole = page(&store, &a, EMPTY, 100).await?;
            judge::fed("the feed of `a` from the empty cursor", &whole, &due)?;
            let none = page(&store, &a, later.at, 100).await?;
            judge::fed("the feed of `a` at its head", &none, &[])?;
            let rest = page(&store, &a, at(1, 2), 100).await?;
            let after = due.get(2..).unwrap_or_default();
            judge::fed("the feed of `a` from its second entry", &rest, after)?;
            Ok(Ran::Held)
        }
        .await,
    )
}
