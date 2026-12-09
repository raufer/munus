// SPDX-License-Identifier: Apache-2.0
//! React (§8.2): the courier, the plane's one actor in time, as one pass over a space at a time.
//!
//! [`React`] is the decider of one pass, in two halves. Its first half names the revision and
//! what falls due by the time, then what each due fact's end rests on: for a hold, its role, its
//! last heartbeat and work, the holds that cover its seat and, where its end has come, the tasks
//! held under it (`holds`); for a task, the entries under the act that made it and its budgets
//! (`tasks`). Its checks make the reactions in §8.2's order, each the plane's own entry, applied,
//! with when it was due and an id derived from the kind of reaction, the fact it acts on and the
//! space's generation. They are made by the functions an act records what falls due on its own
//! facts with (§8.1, step 4), so that an end recorded by an act and one recorded by the courier
//! are one entry.
//!
//! Built are step 1, the ends of holds by lease or term, each returning what was in hand to its
//! seat, in the order of the takes that began them, until none is left; and step 4, the deadlines
//! of tasks, in the order of the revisions that made them. Every other reaction that has fallen
//! due stops the whole pass as not built before anything is decided, so that a pass is never
//! recorded in part: the end of a hold's source, which the model does not record; a gated act's
//! expiry (step 2); a question whose time to reply has come (step 3); a set's deadline and the end
//! of a copy under it (steps 5 and 6); and the start of a task gated at a cap (step 7). The
//! reactions at doors (steps 8 to 11) need a door, which no act of the kernel opens. A pass with
//! nothing due records nothing.

mod holds;
mod tasks;

use alloc::vec::Vec;

use crate::admit::due::Fallen;
use crate::shape::act::Gated;
use crate::shape::ask::{Decider, Fault, Reacted, Round, Stop, kind};
use crate::shape::ledger::{Fact, Space, Time};
use crate::shape::saying::Set;
use crate::shape::seats::Hold;

/// The decider of one pass of the courier over a space (§8.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct React;

impl Decider for React {
    type Happened = Space;
    type Output = Reacted;

    fn reads(_: &Space, now: Time, round: &mut Round<'_>) {
        round.read::<kind::Revision>(());
        let Some(due) = round.read::<kind::Due>(now) else {
            return;
        };
        for fact in due {
            match fact {
                Fact::Hold(Hold::Live(live)) => holds::reads(live, now, round),
                Fact::Task(found) => tasks::reads(found, round),
                Fact::Hold(Hold::Ended(_))
                | Fact::Role(_)
                | Fact::Message(_)
                | Fact::Gated(_)
                | Fact::Offer(_)
                | Fact::Set(_)
                | Fact::Clause(_) => {}
            }
        }
    }

    fn checks(_: &Space, now: Time, round: &mut Round<'_>) -> Result<Reacted, Stop> {
        let at = *round.need::<kind::Revision>(())?;
        let due = round.need::<kind::Due>(now)?;
        let mut lives = Vec::new();
        let mut owed = Vec::new();
        for fact in due {
            match fact {
                Fact::Hold(Hold::Live(live)) => lives.push(live),
                Fact::Task(crate::shape::task::Task::Closed(_))
                | Fact::Hold(Hold::Ended(_))
                | Fact::Gated(Gated::Passed(_) | Gated::Ended(_))
                | Fact::Set(Set::Closed(_))
                | Fact::Role(_)
                | Fact::Message(_)
                | Fact::Offer(_)
                | Fact::Clause(_) => return Err(no_time()),
                Fact::Task(found) => owed.push(found),
                Fact::Gated(Gated::Waiting(_)) => return Err(tasks::not_built(tasks::EXPIRY)),
                Fact::Set(Set::Open(_)) => return Err(tasks::not_built(tasks::SETS)),
            }
        }
        holds::stops(&lives)?;
        tasks::stops(&owed, now)?;
        let fallen = holds::ended(lives, Fallen::default(), at, now, round)?;
        let fallen = tasks::expired(&owed, fallen, at, now, round)?;
        Ok(fallen.reacted())
    }
}

/// The fault of a fact answered as due that falls due at no time: a closed task, an ended hold, a
/// live hold whose role has neither a lease nor a term, and any fact of a kind that is never due.
pub(crate) const fn no_time() -> Stop {
    Stop::Fault(Fault("a fact answered as due that falls due at no time"))
}
