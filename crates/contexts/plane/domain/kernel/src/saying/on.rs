// SPDX-License-Identifier: Apache-2.0
//! Who may act on a task (§4.4, §4.5, §8.4, rule 3): its custodian; or, where nobody holds it, a
//! holder of its seat, for whom the act lands the take first, in the same step; and nobody else.
//! What a report and a refusal state, and the custody a take begins.

use alloc::vec::Vec;

use crate::saying::custody::Landing;
use crate::saying::task;
use crate::shape::ledger::{Id, Name, Time};
use crate::shape::parties::{Party, Principal, Runtime};
use crate::shape::seats::{Live, Seat};
use crate::shape::task::{Custodian, Custody, Milestones, Task};

/// A `report` on a task (§4.4, §4.5): a report on work, which takes it on, or a completion
/// report, which completes it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Report {
    /// The task.
    pub task: Id,
    /// Whether it is of kind `completion`.
    pub completion: bool,
}

/// A `refuse` of a task by the seat addressed, with its reason as given (§4.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Refuse {
    /// The task.
    pub task: Id,
    /// The reason given, where one is.
    pub reason: Option<Name>,
}

/// How the author of an act on a task stands to it (§4.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// It is the task's custodian.
    Custodian,
    /// Nobody holds the task, and the author holds its seat: its act lands the take first.
    Lands,
    /// It holds neither the task nor, where another holds it or it has ended, its seat.
    Neither,
}

/// Returns whether `custodian` is `principal` acting as `seat`: a custody is acted under by the
/// principal that took it, as the seat it took it as (§4.4, §4.7).
#[must_use]
pub fn is(custodian: &Custodian, principal: &Principal, seat: &Seat) -> bool {
    match custodian {
        Custodian::Runtime(runtime) => runtime.principal == *principal && runtime.seat == *seat,
        Custodian::Seat {
            seat: holder,
            principal: taker,
        } => taker == principal && holder == seat,
    }
}

/// Returns how `principal`, acting as `seat`, stands to `found`, by `hold`, the hold of the task's
/// seat it holds, its registration there or a binding its seat holds, where it holds one (§4.4).
#[must_use]
pub fn stands(found: &Task, principal: &Principal, seat: &Seat, hold: Option<&Live>) -> Stands {
    match task::custody(found) {
        Some(custody) if is(&custody.custodian, principal, seat) => Stands::Custodian,
        None if hold.is_some() && task::open(found) => Stands::Lands,
        Some(_) | None => Stands::Neither,
    }
}

/// Returns the custody that a take by `principal`, acting as `seat`, of a task at `to` begins at
/// `now`, under `hold`, and how the take lands (§4.4): at an agent's seat, its runtime at the
/// registration's incarnation, and the take moves custody; at a seat that parties hold, the seat
/// that holds it with the principal that took it, and the take takes the task on.
#[must_use]
pub fn custody(
    principal: &Principal,
    seat: &Seat,
    to: &Seat,
    hold: &Live,
    now: Time,
) -> (Custody, Landing) {
    let (custodian, landing) = if to == seat {
        (
            Custodian::Runtime(Runtime {
                principal: principal.clone(),
                seat: seat.clone(),
                incarnation: hold.generation,
            }),
            Landing::Moves,
        )
    } else {
        (
            Custodian::Seat {
                seat: seat.clone(),
                principal: principal.clone(),
            },
            Landing::TakesOn,
        )
    };
    (
        Custody {
            custodian,
            source: hold.id.clone(),
            milestones: Milestones {
                handed: None,
                taken: Some(now),
                shown: None,
            },
        },
        landing,
    )
}

/// Returns the seats `principal` held a task in custody as, under its custody now and every
/// former one: a party that held custody records a cost as one of them, even after that custody
/// ended (§1.5).
#[must_use]
pub fn held_as(found: &Task, principal: &Principal) -> Vec<Party> {
    let history = task::history(found);
    history
        .formers
        .iter()
        .map(|former| &former.custody)
        .chain(task::custody(found))
        .filter_map(|custody| match &custody.custodian {
            Custodian::Runtime(runtime) if runtime.principal == *principal => {
                Some(Party::Seat(runtime.seat.clone()))
            }
            Custodian::Seat {
                seat,
                principal: taker,
            } if taker == principal => Some(Party::Seat(seat.clone())),
            Custodian::Runtime(_)
            | Custodian::Seat {
                seat: _,
                principal: _,
            } => None,
        })
        .collect()
}

/// Returns whether `principal` ever held `found` in custody: a late completion or answer by one
/// that never held it is refused (§8.1).
#[must_use]
pub fn ever_held(found: &Task, principal: &Principal) -> bool {
    let history = task::history(found);
    history
        .formers
        .iter()
        .map(|former| &former.custody)
        .chain(task::custody(found))
        .any(|custody| match &custody.custodian {
            Custodian::Runtime(runtime) => runtime.principal == *principal,
            Custodian::Seat {
                seat: _,
                principal: taker,
            } => taker == principal,
        })
}
