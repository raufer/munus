// SPDX-License-Identifier: Apache-2.0
//! The answers about holds: each a read of the store's index by region or by party, filtered by
//! the kernel's own predicates (`seats::region::covers`, a hold's being live, its holder). Where
//! the composing of what an index found would be a rule of the machine's own, it stops instead.

use kernel::seats::region::covers;
use kernel::shape::ask::{Answers, kind};
use kernel::shape::parties::{Capacity, Chain, Party, Principal};
use kernel::shape::seats::{Hold, Holder, Live, Region, Seat};
use store::{Anchor, Beside, By, Ledger};

use super::as_hold;
use crate::converse::{Asking, Halt};
use crate::machine::{Failed, Machine};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Answers the chain of holds a principal acts under as a seat, where it names no capacity:
    /// its live registration of the seat, and no binding (§2). A capacity named, or two
    /// registrations of the principal that cover the seat, stop as not built.
    pub(super) async fn chain(
        &self,
        asking: &mut Asking<'_>,
        key: &(Principal, Seat, Option<Capacity>),
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let (principal, seat, capacity) = key;
        if capacity.is_some() {
            return Err(Halt::Failed(Failed::NotBuilt(
                "the machine reads no chain in a capacity named".to_owned(),
            )));
        }
        let holder = Holder::Principal(principal.clone());
        let mut registrations = self
            .holds(asking, By::Region(Region::Seat(seat.clone())))
            .await?
            .into_iter()
            .filter_map(live)
            .filter(|live| live.holder == holder && covers(&live.region, seat));
        let registration = registrations.next();
        if registrations.next().is_some() {
            return Err(Halt::Failed(Failed::NotBuilt(
                "the machine reads no chain where two registrations of one principal cover the seat"
                    .to_owned(),
            )));
        }
        let chain = registration.map(|registration| Chain {
            registration,
            binding: None,
        });
        known.put::<kind::Chain>(key.clone(), chain);
        Ok(())
    }

    /// Answers every live hold that covers a seat (§8.1, step 4).
    pub(super) async fn holders(
        &self,
        asking: &mut Asking<'_>,
        seat: &Seat,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let holds = self
            .holds(asking, By::Region(Region::Seat(seat.clone())))
            .await?;
        let holders = (holds.into_iter())
            .filter(|hold| live(hold.clone()).is_some_and(|live| covers(&live.region, seat)))
            .collect();
        known.put::<kind::Holders>(seat.clone(), holders);
        Ok(())
    }

    /// Answers the holds whose region overlaps a region, as the store's index keeps them: each
    /// live one, and each that lapsed, whose place a `delay` may still hold (`ledger::keys`).
    pub(super) async fn overlapping(
        &self,
        asking: &mut Asking<'_>,
        region: &Region,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let holds = self.holds(asking, By::Region(region.clone())).await?;
        known.put::<kind::Overlapping>(region.clone(), holds);
        Ok(())
    }

    /// Answers every live hold a seat holds: its bindings (§2).
    pub(super) async fn held(
        &self,
        asking: &mut Asking<'_>,
        seat: &Seat,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let holder = Holder::Seat(seat.clone());
        let holds = self
            .holds(asking, By::Party(Party::Seat(seat.clone())))
            .await?;
        let held = (holds.into_iter())
            .filter(|hold| live(hold.clone()).is_some_and(|live| live.holder == holder))
            .collect();
        known.put::<kind::Held>(seat.clone(), held);
        Ok(())
    }

    /// The holds among the facts a read of the space by `by` finds, in the order it finds them.
    async fn holds(&self, asking: &mut Asking<'_>, by: By) -> Result<Vec<Hold>, Halt> {
        let facts = self.facts(asking, by).await?;
        Ok(facts.into_iter().filter_map(as_hold).collect())
    }
}

/// A hold, where it is live.
fn live(hold: Hold) -> Option<Live> {
    match hold {
        Hold::Live(live) => Some(live),
        Hold::Ended(_) => None,
    }
}
