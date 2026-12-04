// SPDX-License-Identifier: Apache-2.0
//! The courier's loop (§8.2): one pass over every space that has something due, each space's pass
//! its machine's own ([`Machine::react`]). The store's due list across the spaces
//! ([`store::Courier::due`]) names the spaces, the earliest due first; each pass then reads its own
//! space by due time at the head it pins, and decides on that alone.
//!
//! The text's properties of the courier hold by construction, each where it is kept:
//! - **no reaction is lost:** what is due stays on the list until a step moves its fact, so a pass
//!   that stops, fails or loses its commit's answer leaves it for the next; and a list read to its
//!   limit says more may wait ([`Passes::more`]);
//! - **none takes effect twice:** a pass commits only at the head it read, and the plane's entry of
//!   an end has its id from the fact and the generation, which the store records once; a pass
//!   after a pass finds nothing left of what the first did;
//! - **a pass that meets what is not built stops its own space alone:** each space's pass is its
//!   own conversation and step, and its stop is told beside the others' passes.
//!
//! The loop is one pass: when to pass again is its caller's.

use kernel::shape::ledger::Space;
use store::{Anchor, Beside, Courier, Ledger};

use crate::machine::{Failed, Machine, Pass};

/// What one space's pass came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passed {
    /// The space.
    pub space: Space,
    /// Its pass: landed or quiet; or not built, or failed, which leave what is due for the next.
    pub pass: Result<Pass, Failed>,
}

/// What one pass of the courier over the spaces came to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Passes {
    /// Each space the due list named, in the order it first named them.
    pub spaces: Vec<Passed>,
    /// Whether the list was read to its limit, so that more may be due than it named.
    pub more: bool,
}

/// Passes once over each space with something due by the store's time, as the due list of `store`
/// names them, read to at most `limit` items, and at least one: each through the machine among `machines` that
/// serves it, all of them on `store`.
///
/// # Errors
///
/// The store's error where its time or its due list cannot be read: then no space is passed. A
/// space's own pass that stops or fails is told in its [`Passed`], and the others go on; so is a
/// space the list names that no machine among `machines` serves, as a fault.
pub async fn pass<C: Ledger + Courier, S: Ledger + Beside, A: Anchor>(
    store: &C,
    machines: &[&Machine<S, A>],
    limit: usize,
) -> Result<Passes, Failed> {
    let limit = limit.max(1);
    let now = store.time().await.map_err(Failed::Store)?;
    let due = store.due(now, limit).await.map_err(Failed::Store)?;
    let mut spaces: Vec<Space> = Vec::new();
    for item in &due {
        if !spaces.contains(&item.space) {
            spaces.push(item.space.clone());
        }
    }
    let mut passed = Vec::with_capacity(spaces.len());
    for space in spaces {
        let pass = match machines.iter().find(|machine| machine.serves(&space)) {
            Some(machine) => machine.react().await,
            None => Err(Failed::Fault(format!(
                "the space `{}` has something due, and no machine given serves it",
                space.0.0
            ))),
        };
        passed.push(Passed { space, pass });
    }
    Ok(Passes {
        spaces: passed,
        more: due.len() >= limit,
    })
}
