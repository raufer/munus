// SPDX-License-Identifier: Apache-2.0
//! The anchor: one small record outside what a backup restores, so that a restore cannot bring
//! an old generation back (§1.1; §9, clause 4).
//!
//! It holds five things: the store's era; each space's generation; the last signed checkpoint;
//! the counts from which the plane makes its ids, so that no restore makes an id twice (§9,
//! clause 3); and each space's highest revision issued, so that the revision goes on past every
//! revision issued before a restore (§1.1). Nothing in it goes back: every value an advance or a
//! record names must be after the one that stands, or the call is refused and writes nothing.
//! That also orders two writers that read the same value: the second is refused. Every number it
//! holds is below 2^63, as a store's are, so a value it is given that is not is refused whole.
//! An anchor that outlives its process holds, after a call its process's end cut short, what
//! stood before the call or what the call answered, never a part of each.
//!
//! The highest revision issued is kept by a block reserved ahead, which is the plane's duty: the
//! anchor holds a revision at or past every revision a step of the space has landed at, and before
//! the plane lets a step land past it, it advances it past that step, a block ahead, so that the
//! anchor is written once a block and not once a step. After a restore, of a place kept or of a
//! place lost and put back in a new one, the plane's own entry goes past it, at the space's next
//! generation.
//!
//! The rule has one implementation, [`Anchored::advanced`] and [`Anchored::recorded`]: every
//! anchor, in memory, as a file or as an object, applies them and writes what they return.
//!
//! The plane compares the store with its anchor; a store knows nothing of its anchor.
//! [`MemoryAnchor`] keeps one in memory, for a run that keeps nothing and for tests.

use std::collections::BTreeMap;
use std::future::ready;
use std::sync::{Mutex, MutexGuard, PoisonError};

use kernel::shape::ledger::{Generation, Name, Revision, Space};

use crate::{Capability, Error, Store};

/// Counts the store's restores and promotions of a replica: a step written in an older era is
/// refused, so a writer cut off across either is shut out.
///
/// # Examples
///
/// ```
/// use munus_store::Era;
///
/// assert!(Era(2) > Era(1));
/// assert_eq!(Era::default(), Era(0));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Era(pub u64);

/// Names the record kept outside what a backup restores: the era, each space's generation, the
/// last signed checkpoint, the counts of made ids and each space's highest revision issued.
pub trait Anchor {
    /// Returns what the anchor holds.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the anchor does not answer; [`Error::Unreadable`] when what
    /// it holds does not read back.
    fn read(&self) -> impl Future<Output = Result<Anchored, Error>> + Send;

    /// Moves forward each value the advance names, all at once, as [`Anchored::advanced`] says,
    /// and returns what the anchor holds after it.
    ///
    /// The values are taken in the order the advance names them, and each must be after what
    /// stands when it is reached: a generation, a count or a highest revision issued named twice
    /// at one value is refused, and named twice ascending, the last stands. An advance that names
    /// nothing changes nothing.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when a value it names is not below 2^63, before any other check, and
    /// nothing is written; [`Error::AdvanceBehind`] when a value it names is not after what
    /// stands, and nothing is written; [`Error::Unavailable`] when the anchor does not answer;
    /// [`Error::Unreadable`] when what it holds does not read back.
    fn advance(&self, to: Advance) -> impl Future<Output = Result<Anchored, Error>> + Send;

    /// Records a signed checkpoint in place of the last, as [`Anchored::recorded`] says, and
    /// returns what the anchor holds after it. The first checkpoint may take any number, 0
    /// included.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when its number is not below 2^63, before any other check, and nothing
    /// is written; [`Error::AdvanceBehind`] when its number is not after the last one's, and
    /// nothing is written; [`Error::Unavailable`] when the anchor does not answer;
    /// [`Error::Unreadable`] when what it holds does not read back.
    fn record(
        &self,
        checkpoint: Checkpoint,
    ) -> impl Future<Output = Result<Anchored, Error>> + Send;
}

/// Holds what an anchor keeps.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Anchored {
    /// The store's era.
    pub era: Era,
    /// Each space's generation (§1.1).
    pub generations: BTreeMap<Space, Generation>,
    /// The last signed checkpoint, or none before the first.
    pub checkpoint: Option<Checkpoint>,
    /// Each count of made ids, by its space and the word of its kind (§9, clause 3).
    pub counts: BTreeMap<(Space, Name), u64>,
    /// Each space's highest revision issued, or a revision past it: before the plane lets a step
    /// land at a revision past the one held, it advances it past that step, a block ahead, and
    /// after a restore its own entry goes past it (§1.1).
    pub issued: BTreeMap<Space, Revision>,
}

/// Names the values an advance moves forward; a value it does not name stays as it is.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Advance {
    /// The era it moves to, or none.
    pub era: Option<Era>,
    /// The generation each space moves to.
    pub generations: Vec<(Space, Generation)>,
    /// The value each count moves to.
    pub counts: Vec<Count>,
    /// The highest revision issued that each space moves to.
    pub issued: Vec<(Space, Revision)>,
}

/// Names the value one count of made ids moves to: the plane makes its next ids of that kind,
/// in that space, from it (§9, clause 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Count {
    /// The space it is kept for.
    pub space: Space,
    /// The word of its kind of id: a task, a set, a gated act, a message, a post, a record or
    /// an answer.
    pub kind: Name,
    /// The value it moves to: how many ids of its kind the plane has made in the space, or a
    /// number past that. The next id the plane makes is the one after it, `next + 1`, as the
    /// kernel's `Made` question takes an act's `n`-th id of a kind to be the `n`-th after the
    /// count.
    pub next: u64,
}

/// Holds the last signed checkpoint, as the plane signed it, with its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    /// Its number: each checkpoint's is after the one before.
    pub number: u64,
    /// The bytes the plane signed, which the anchor never reads.
    pub signed: Vec<u8>,
}

impl Anchored {
    /// Returns what an anchor holds after an advance, or the refusal of it: the rule every
    /// anchor applies before it writes.
    ///
    /// The values are taken in the order the advance names them, and each must be after what
    /// stands when it is reached; a generation, a count or a highest revision issued that the
    /// anchor does not hold stands at 0. So a generation, a count or a highest revision issued
    /// named twice at one value is refused, and named twice ascending, the last stands. An advance
    /// that names nothing returns what is held. Before any of that, every value it names must be
    /// below 2^63.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when a value it names is not below 2^63, whatever else it names;
    /// [`Error::AdvanceBehind`] when a value it names is not after what stands.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_store::{Advance, Anchored, Era, Error};
    ///
    /// let held = Anchored::default();
    /// let forward = Advance { era: Some(Era(1)), ..Advance::default() };
    /// let after = held.advanced(&forward).unwrap();
    /// assert_eq!(after.era, Era(1));
    /// assert_eq!(after.advanced(&forward), Err(Error::AdvanceBehind));
    /// ```
    pub fn advanced(&self, to: &Advance) -> Result<Self, Error> {
        let mut named = (to.era.iter().map(|era| era.0))
            .chain(to.generations.iter().map(|(_, generation)| generation.0))
            .chain(to.counts.iter().map(|count| count.next))
            .chain(to.issued.iter().map(|(_, revision)| revision.0));
        if !named.all(below) {
            return Err(Error::TooLarge);
        }
        let mut next = self.clone();
        if let Some(era) = to.era {
            if era <= next.era {
                return Err(Error::AdvanceBehind);
            }
            next.era = era;
        }
        for (space, generation) in &to.generations {
            // A space the anchor does not hold yet stands at generation 0.
            let stands = next.generations.get(space).copied().unwrap_or_default();
            if *generation <= stands {
                return Err(Error::AdvanceBehind);
            }
            next.generations.insert(space.clone(), *generation);
        }
        for count in &to.counts {
            let key = (count.space.clone(), count.kind.clone());
            // A count the anchor does not hold yet stands at 0.
            let stands = next.counts.get(&key).copied().unwrap_or_default();
            if count.next <= stands {
                return Err(Error::AdvanceBehind);
            }
            next.counts.insert(key, count.next);
        }
        for (space, revision) in &to.issued {
            // A space whose highest revision issued the anchor does not hold yet stands at 0.
            let stands = next.issued.get(space).copied().unwrap_or_default();
            if *revision <= stands {
                return Err(Error::AdvanceBehind);
            }
            next.issued.insert(space.clone(), *revision);
        }
        Ok(next)
    }

    /// Returns what an anchor holds after a checkpoint is recorded in place of the last, or the
    /// refusal of it: the rule every anchor applies before it writes. The first checkpoint may
    /// take any number below 2^63, 0 included, and everything else held stays.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when its number is not below 2^63; [`Error::AdvanceBehind`] when its
    /// number is not after the last checkpoint's.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_store::{Anchored, Checkpoint, Error};
    ///
    /// let first = Checkpoint { number: 0, signed: b"signed".to_vec() };
    /// let after = Anchored::default().recorded(first.clone()).unwrap();
    /// assert_eq!(after.checkpoint, Some(first.clone()));
    /// assert_eq!(after.recorded(first), Err(Error::AdvanceBehind));
    /// ```
    pub fn recorded(&self, checkpoint: Checkpoint) -> Result<Self, Error> {
        if !below(checkpoint.number) {
            return Err(Error::TooLarge);
        }
        if let Some(last) = &self.checkpoint
            && checkpoint.number <= last.number
        {
            return Err(Error::AdvanceBehind);
        }
        let mut next = self.clone();
        next.checkpoint = Some(checkpoint);
        Ok(next)
    }
}

/// Returns whether a number is below 2^63, as every number an anchor holds is.
const fn below(number: u64) -> bool {
    number < 1 << 63
}

/// Keeps an anchor in memory, for a run that keeps nothing and for tests.
///
/// It lacks every [`Capability`]: nothing in it outlives its process, it has no replica and no
/// backup, and only its own process writes it.
///
/// # Examples
///
/// ```
/// use std::pin::pin;
/// use std::task::{Context, Poll, Waker};
///
/// use munus_store::{Advance, Anchor, Era, MemoryAnchor};
///
/// let anchor = MemoryAnchor::new();
/// let advance = Advance { era: Some(Era(1)), ..Advance::default() };
/// let mut future = pin!(anchor.advance(advance));
/// let Poll::Ready(Ok(held)) = future.as_mut().poll(&mut Context::from_waker(Waker::noop())) else {
///     panic!("the anchor in memory answers at once");
/// };
/// assert_eq!(held.era, Era(1));
/// ```
#[derive(Debug, Default)]
pub struct MemoryAnchor {
    held: Mutex<Anchored>,
}

impl MemoryAnchor {
    /// Returns an anchor in memory at era 0, holding nothing else.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns what it holds, to read or to change.
    fn held(&self) -> MutexGuard<'_, Anchored> {
        // A holder that panicked left the record whole: a change is made on a copy and put in
        // place in one assignment.
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts in place what `how` makes of the record, or leaves it as it is on a refusal.
    fn change(
        &self,
        how: impl FnOnce(&Anchored) -> Result<Anchored, Error>,
    ) -> Result<Anchored, Error> {
        let mut held = self.held();
        let next = how(&held)?;
        held.clone_from(&next);
        Ok(next)
    }
}

impl Anchor for MemoryAnchor {
    fn read(&self) -> impl Future<Output = Result<Anchored, Error>> + Send {
        ready(Ok(self.held().clone()))
    }

    fn advance(&self, to: Advance) -> impl Future<Output = Result<Anchored, Error>> + Send {
        ready(self.change(|held| held.advanced(&to)))
    }

    fn record(
        &self,
        checkpoint: Checkpoint,
    ) -> impl Future<Output = Result<Anchored, Error>> + Send {
        ready(self.change(|held| held.recorded(checkpoint)))
    }
}

impl Store for MemoryAnchor {
    fn lacks(&self) -> &[Capability] {
        Capability::ALL
    }
}
