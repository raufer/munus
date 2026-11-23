// SPDX-License-Identifier: Apache-2.0
//! Copies at one seat (§4.7): how many a seat's places allow, the copies a send of several opens
//! beside its first, at its seat or at each address of a selection, and the rule that one principal holds, or has held to its end, at most one
//! copy of what was said at one seat, however its take lands (P1). A copy with no line ends by
//! itself, and its ending is served to its sender as any task's is.

use alloc::vec::Vec;

use crate::saying::task;
use crate::shape::ask::Fault;
use crate::shape::envelope::Label;
use crate::shape::ledger::Id;
use crate::shape::parties::{Party, Principal};
use crate::shape::seats::{Places, Seat};
use crate::shape::task::{Changed, Custodian, Task, Waiting};
use crate::shape::turn::{Item, Served};

/// Returns whether `copies` are more than a seat of a role whose places are `places` has: above
/// the upper end of its places, where they have one, and `any` has none; one copy is never more
/// (§4.7).
#[must_use]
pub fn more_than_places(copies: u32, places: Places) -> bool {
    copies > 1 && places.upper.is_some_and(|upper| upper < copies)
}

/// Returns the copies a send of several opens beside `first`, the task its first copy is, one under
/// each id of `at` at its seat, in order: each the same task as the first, waiting under its own id
/// at its own address, which its envelope names as owing, and served to that address's head as a
/// `task` (§4.2, §4.6, §4.7). The copies at one seat are all at the first copy's address; a
/// selection gives each of its seats one.
///
/// # Errors
///
/// A [`Fault`] for a first copy that does not wait with the plane, as a task a send opens does.
pub fn copied(first: &Task, at: &[(Id, Seat)]) -> Result<Vec<(Task, Served)>, Fault> {
    match first {
        Task::Waiting(Waiting {
            id: _,
            envelope,
            message,
            to: _,
            taken_on,
            aside,
            history,
        }) => Ok(at
            .iter()
            .map(|(id, to)| {
                let mut owing = envelope.clone();
                for (label, party) in &mut owing.parties {
                    if *label == Label::Debtor {
                        *party = Party::Seat(to.clone());
                    }
                }
                let copy = Task::Waiting(Waiting {
                    id: id.clone(),
                    envelope: owing,
                    message: message.clone(),
                    to: to.clone(),
                    taken_on: *taken_on,
                    aside: *aside,
                    history: history.clone(),
                });
                let served = Served {
                    seat: to.clone(),
                    word: Item::Task,
                    fact: id.clone(),
                };
                (copy, served)
            })
            .collect()),
        Task::Gated(_) | Task::Taken(_) | Task::Working(_) | Task::Closed(_) => Err(Fault(
            "a send's first copy that does not wait with the plane",
        )),
    }
}

/// Returns whether `principal` holds, or has held to its end, another copy of what `taking` is a
/// copy of, at the same seat: among `copies`, the tasks its message opened, one other than
/// `taking`, at its address, whose custody now, or one that ended with the task, `principal` took,
/// whichever agent's seat it acted as (§4.7, P1). A custody released, transferred, returned or taken
/// back frees it; one that ended with its task does not, whatever the ending.
#[must_use]
pub fn held_another(copies: &[Task], taking: &Task, principal: &Principal) -> bool {
    copies
        .iter()
        .filter(|copy| {
            task::id(copy) != task::id(taking)
                && task::message(copy) == task::message(taking)
                && task::to(copy) == task::to(taking)
        })
        .any(|copy| {
            let held_to_its_end = task::history(copy)
                .formers
                .iter()
                .filter(|former| to_its_end(former.changed))
                .map(|former| &former.custody);
            task::custody(copy)
                .into_iter()
                .chain(held_to_its_end)
                .any(|custody| taker(&custody.custodian) == principal)
        })
}

/// Returns whether a custody that changed so was held to its task's end: a release, a transfer, a
/// return and a take-back each leave the task open without it (§4.4, §4.7).
const fn to_its_end(changed: Changed) -> bool {
    match changed {
        Changed::Ended => true,
        Changed::Released | Changed::Transferred | Changed::Returned | Changed::TakenBack => false,
    }
}

/// Returns the principal that took a custody, which one copy each and a line count (§4.7).
#[must_use]
pub const fn taker(custodian: &Custodian) -> &Principal {
    match custodian {
        Custodian::Runtime(runtime) => &runtime.principal,
        Custodian::Seat { seat: _, principal } => principal,
    }
}
