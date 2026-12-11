// SPDX-License-Identifier: Apache-2.0
//! The courier's loop (§8.2): one pass over each space that has something due, each space's pass
//! its machine's own ([`Machine::react`]). The store's due list across the spaces
//! ([`store::Courier::due`]) names the spaces; each pass then reads its own space by due time at
//! the head it pins, and decides on that alone.
//!
//! The loop reads the list on, page by page, from where its caller says, past each space it has
//! passed: a space whose pass stops at what is not built keeps its items on the list, the earliest
//! perhaps, and is passed once and read past, so that it never holds back the spaces after it.
//! Each item read is after the one before it, or the call ends as a fault, so that a store that
//! does not read on never holds the loop.
//!
//! The text's properties of the courier hold by construction, each where it is kept:
//! - **no reaction is lost:** what is due stays on the list until a step moves its fact, so a pass
//!   that stops, fails or loses its commit's answer leaves it for the next; and a call that stops
//!   at its limit says where to read on ([`Passes::more`]);
//! - **none takes effect twice:** a pass commits only at the head it read, and the plane's entry of
//!   an end has its id from the fact and the generation, which the store records once; a pass
//!   after a pass finds nothing left of what the first did;
//! - **a pass that meets what is not built stops its own space alone:** each space's pass is its
//!   own conversation and step, and its stop is told beside the others' passes.
//!
//! [`pass`] is one call of the loop, from where its caller says. [`run`] is the loop itself, and
//! the one thing that passes: it calls [`pass`]'s way, read on from where each call stopped, and
//! then waits on the host's seam for a nudge of any space, the earliest due time after the time it
//! began, or [`EVERY`], whichever comes first, so that when to pass is the machine's.

use kernel::shape::ledger::{Id, Name, Space, Time};
use store::{Anchor, Beside, Courier, Due, Ledger};

use crate::follow::{EVERY, Nudge};
use crate::machine::{Failed, Machine, Pass};

/// The most spaces one call of [`run`] passes before it reports them, and the most items each
/// page of the due list it reads holds.
pub const SPACES: usize = 16;

/// The furthest time the store's due list is read by, to find what falls due next: below 2^63,
/// as every time a store holds.
const FURTHEST: Time = Time(u64::MAX >> 1);

/// What one space's pass came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passed {
    /// The space.
    pub space: Space,
    /// Its pass: landed or quiet; or not built, or failed, which leave what is due for the next.
    pub pass: Result<Pass, Failed>,
}

/// What one call of the courier's loop came to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Passes {
    /// The store's time the call read and passed at: what was due by it, of the spaces it passed.
    /// A report of an earlier call, made before a time was moved, says an earlier time, so that a
    /// caller waiting for a pass at the time it moved to is never answered by it.
    pub at: Time,
    /// Each space passed, once each, in the order the due list first named them.
    pub spaces: Vec<Passed>,
    /// Where the call stopped short of the list's end, at its limit of spaces: the last item it
    /// read, of the last space it passed, after which spaces may be due that it did not pass, and
    /// from which the next call reads on to reach them. None where it read the list to its end:
    /// then every space due by the call's time after where it began was passed once, but the space
    /// of `from`, which the call read past and did not pass; what of it fell due since the call
    /// that stopped there passed it waits for a call from the start.
    pub more: Option<Due>,
}

/// Runs the courier's loop over the spaces `machines` serve, all on `store`, for as long as its
/// caller polls it, and tells `report` what each call came to, a call that passed nothing among
/// them. Each time round it passes once over each space with something due by the store's time,
/// its calls of at most [`SPACES`] spaces each read on from where the last stopped, and never a
/// space twice; then it waits on `seam` ([`Nudge::nudged_any`]) for a nudge of any space, for the
/// earliest due time after the time it began, or for [`EVERY`] after it, whichever comes first.
/// So a step in any space, which may make something due, is read at once; what falls due is
/// passed at its time; and what a lost nudge would have told, or a step of another process, is
/// passed within one interval. It takes no nudge from a follower, and nothing else starts a pass.
///
/// # Errors
///
/// It returns only where a call of the store fails, or the due list does not read on, with that
/// failure, as [`pass`] says: what is due stays on the list, and a call again starts afresh. A
/// space's own pass that stops or fails is told to `report` beside the others', and the loop goes
/// on.
pub async fn run<C, S, A, N>(
    store: &C,
    machines: &[&Machine<S, A>],
    seam: &N,
    mut report: impl FnMut(Passes),
) -> Failed
where
    C: Ledger + Courier,
    S: Ledger + Beside,
    A: Anchor,
    N: Nudge,
{
    loop {
        if let Err(failed) = ran(store, machines, seam, &mut report).await {
            return failed;
        }
    }
}

/// Goes once round the loop: passes once over each space due by the store's time, each call
/// reported, then waits for a nudge, the next due time or the interval.
async fn ran<C, S, A, N>(
    store: &C,
    machines: &[&Machine<S, A>],
    seam: &N,
    report: &mut impl FnMut(Passes),
) -> Result<(), Failed>
where
    C: Ledger + Courier,
    S: Ledger + Beside,
    A: Anchor,
    N: Nudge,
{
    let now = store.time().await.map_err(Failed::Store)?;
    let mut visited: Vec<Space> = Vec::new();
    let mut from: Option<Due> = None;
    loop {
        let passes = calls(store, machines, from.as_ref(), SPACES, &visited).await?;
        visited.extend(passes.spaces.iter().map(|one| one.space.clone()));
        from.clone_from(&passes.more);
        report(passes);
        if from.is_none() {
            break;
        }
    }
    let every = Time(now.0.saturating_add(EVERY.0));
    let by = next(store, now).await?.map_or(every, |due| due.min(every));
    seam.nudged_any(by).await;
    Ok(())
}

/// Returns the earliest due time after `now` on the store's due list, where anything falls due
/// after it: the list read by [`FURTHEST`] from `now` on, past each item due by `now`, which a
/// call that began at `now` passed, or which stopped there and waits for what the machine has not
/// built.
///
/// # Errors
///
/// The store's error where a page cannot be read, and a fault where a page gives an item that is
/// not after the one read before it.
async fn next<C: Courier>(store: &C, now: Time) -> Result<Option<Time>, Failed> {
    let mut after = Due {
        space: Space(Name(String::new())),
        about: Id(String::new()),
        at: now,
    };
    loop {
        let page = (store.due(FURTHEST, Some(&after), SPACES).await).map_err(Failed::Store)?;
        let ended = page.len() < SPACES;
        for item in page {
            if !onward(&after, &item) {
                return Err(behind(&after, &item));
            }
            if item.at > now {
                return Ok(Some(item.at));
            }
            after = item;
        }
        if ended {
            return Ok(None);
        }
    }
}

/// Passes once over each space with something due by the store's time, as the due list of `store`
/// names them after `from`, or from its start: at most `limit` spaces, and at least one; the list
/// read on in pages of `limit` items, each space passed once and its later items read past, and
/// so the items of the space of `from`, which the call that stopped there passed. Each space is
/// passed through the machine among `machines` that serves it, all of them on `store`.
///
/// # Errors
///
/// The store's error where its time or a page of its due list cannot be read, and a fault where a
/// page gives an item that is not after the one read before it, in the list's order, which would
/// read the list again without end: then the call ends there, and the spaces it passed keep what
/// their passes did, each safe to pass again. A space's own pass that stops or fails is told in
/// its [`Passed`], and the others go on; so is a space the list names that no machine among
/// `machines` serves, as a fault.
pub async fn pass<C: Ledger + Courier, S: Ledger + Beside, A: Anchor>(
    store: &C,
    machines: &[&Machine<S, A>],
    from: Option<&Due>,
    limit: usize,
) -> Result<Passes, Failed> {
    let began: Vec<Space> = from.map(|item| item.space.clone()).into_iter().collect();
    calls(store, machines, from, limit, &began).await
}

/// One call of the loop, as [`pass`] says, but that it reads past the items of each space of
/// `before`, which its caller passed: the space of `from` for [`pass`], and every space passed
/// since the loop last waited for [`run`].
async fn calls<C: Ledger + Courier, S: Ledger + Beside, A: Anchor>(
    store: &C,
    machines: &[&Machine<S, A>],
    from: Option<&Due>,
    limit: usize,
    before: &[Space],
) -> Result<Passes, Failed> {
    let limit = limit.max(1);
    let now = store.time().await.map_err(Failed::Store)?;
    let mut after = from.cloned();
    let mut passed: Vec<Passed> = Vec::new();
    loop {
        let page = (store.due(now, after.as_ref(), limit).await).map_err(Failed::Store)?;
        let ended = page.len() < limit;
        let mut items = page.into_iter().peekable();
        while let Some(item) = items.next() {
            if let Some(last) = after.as_ref().filter(|last| !onward(last, &item)) {
                return Err(behind(last, &item));
            }
            if before.contains(&item.space) || passed.iter().any(|one| one.space == item.space) {
                after = Some(item);
                continue;
            }
            let space = item.space.clone();
            let pass = match machines.iter().find(|machine| machine.serves(&space)) {
                Some(machine) => machine.react().await,
                None => Err(Failed::Fault(format!(
                    "the space `{}` has something due, and no machine given serves it",
                    space.0.0
                ))),
            };
            passed.push(Passed { space, pass });
            if passed.len() >= limit {
                let read = ended && items.peek().is_none();
                return Ok(Passes {
                    at: now,
                    spaces: passed,
                    more: (!read).then_some(item),
                });
            }
            after = Some(item);
        }
        if ended {
            return Ok(Passes {
                at: now,
                spaces: passed,
                more: None,
            });
        }
    }
}

/// The fault of a due list that gave `item` after `last`, which it is not after in the list's
/// order.
fn behind(last: &Due, item: &Due) -> Failed {
    Failed::Fault(format!(
        "the store's due list gave `{}` of `{}` at {} after `{}` of `{}` at {}, which is not \
         after it in the list's order",
        item.about.0, item.space.0.0, item.at.0, last.about.0, last.space.0.0, last.at.0
    ))
}

/// Returns whether `item` comes after `last` in the due list's order, as the store's port gives
/// it: of due time, then space, then the fact's id, each by its bytes, as a `str` orders.
fn onward(last: &Due, item: &Due) -> bool {
    (item.at.0, item.space.0.0.as_str(), item.about.0.as_str())
        > (last.at.0, last.space.0.0.as_str(), last.about.0.as_str())
}

#[cfg(test)]
mod tests;
