// SPDX-License-Identifier: Apache-2.0
//! The decider of a heartbeat (§1.3, §3.2): what the plane keeps of it, as a [`Heard`]. A heartbeat
//! is heard from the registrant of the hold it names or, for a binding, from a principal that
//! attends the seat that holds it, and is kept where the hold's role keeps its lease alive by one;
//! otherwise the plane keeps nothing of it, refuses nothing, and nothing follows, as the model
//! drops it. It takes no revision. One that names no hold stops as not built: the model has no
//! answer for it.

use alloc::vec::Vec;

use crate::seats::beat::{self, Heartbeat};
use crate::seats::{read, region};
use crate::shape::ask::{Decider, Heard, NotBuilt, Round, Stop, kind};
use crate::shape::ledger::Time;
use crate::shape::seats::{Hold, Holder};

/// The decider of a heartbeat (§1.3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Beat;

/// What a heartbeat that keeps nothing decides.
fn nothing() -> Heard {
    Heard {
        kept: Ok(None),
        due: Vec::new(),
        facts: Vec::new(),
        heads: Vec::new(),
    }
}

impl Decider for Beat {
    type Happened = Heartbeat;
    type Output = Heard;

    fn reads(heartbeat: &Heartbeat, _now: Time, round: &mut Round<'_>) {
        let principal = round.read::<kind::Principal>(heartbeat.credential.clone());
        let Some(Some(hold)) = round.read::<kind::Hold>(heartbeat.hold.clone()) else {
            return;
        };
        let (holder, covered) = read::held(hold);
        round.read::<kind::Role>(region::of(covered).1.clone());
        if let (Holder::Seat(seat), Some((principal, _))) = (holder, principal) {
            round.read::<kind::Chain>((principal.clone(), seat.clone(), None));
        }
    }

    fn checks(heartbeat: &Heartbeat, now: Time, round: &mut Round<'_>) -> Result<Heard, Stop> {
        let (principal, _) = round.need::<kind::Principal>(heartbeat.credential.clone())?;
        let live = match round.need::<kind::Hold>(heartbeat.hold.clone())? {
            Some(Hold::Live(live)) => live,
            Some(Hold::Ended(_)) => return Ok(nothing()),
            None => return Err(Stop::NotBuilt(NotBuilt("a heartbeat that names no hold"))),
        };
        let Some(role) = round.need::<kind::Role>(region::of(&live.region).1.clone())? else {
            return Ok(nothing());
        };
        let chain = match &live.holder {
            Holder::Seat(seat) => round
                .need::<kind::Chain>((principal.clone(), seat.clone(), None))?
                .as_ref(),
            Holder::Principal(_) => None,
        };
        if !beat::breaks(role, live, principal, chain) {
            return Ok(nothing());
        }
        Ok(Heard {
            kept: Ok(Some(beat::kept(role, live, now))),
            due: Vec::new(),
            facts: Vec::new(),
            heads: Vec::new(),
        })
    }
}
