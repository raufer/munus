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
//! The loop is one call: when to call it again, and from where, is its caller's.

use kernel::shape::ledger::Space;
use store::{Anchor, Beside, Courier, Due, Ledger};

use crate::machine::{Failed, Machine, Pass};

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
    let limit = limit.max(1);
    let now = store.time().await.map_err(Failed::Store)?;
    let mut after = from.cloned();
    let began = from.map(|item| &item.space);
    let mut passed: Vec<Passed> = Vec::new();
    loop {
        let page = (store.due(now, after.as_ref(), limit).await).map_err(Failed::Store)?;
        let ended = page.len() < limit;
        let mut items = page.into_iter().peekable();
        while let Some(item) = items.next() {
            if let Some(last) = after.as_ref().filter(|last| !onward(last, &item)) {
                return Err(Failed::Fault(format!(
                    "the store's due list gave `{}` of `{}` at {} after `{}` of `{}` at {}, \
                     which is not after it in the list's order",
                    item.about.0,
                    item.space.0.0,
                    item.at.0,
                    last.about.0,
                    last.space.0.0,
                    last.at.0
                )));
            }
            if began == Some(&item.space) || passed.iter().any(|one| one.space == item.space) {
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
                    spaces: passed,
                    more: (!read).then_some(item),
                });
            }
            after = Some(item);
        }
        if ended {
            return Ok(Passes {
                spaces: passed,
                more: None,
            });
        }
    }
}

/// Returns whether `item` comes after `last` in the due list's order, as the store's port gives
/// it: of due time, then space, then the fact's id, each by its bytes, as a `str` orders.
fn onward(last: &Due, item: &Due) -> bool {
    (item.at.0, item.space.0.0.as_str(), item.about.0.as_str())
        > (last.at.0, last.space.0.0.as_str(), last.about.0.as_str())
}

#[cfg(test)]
mod tests;
