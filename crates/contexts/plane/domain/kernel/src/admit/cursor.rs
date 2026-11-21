// SPDX-License-Identifier: Apache-2.0
//! A cursor (§4.6): a runtime reports that it has shown a seat's head through a position, after
//! the thing was shown. It is a signal: it takes no revision. What the plane keeps is the furthest
//! position the registration reported at the seat; a cursor of a task its author does not hold
//! keeps nothing, as the model keeps nothing of it, and is refused nothing.

use crate::admit::task;
use crate::saying::on;
use crate::saying::task as read;
use crate::saying::turn::{self, Show};
use crate::shape::ask::{Decider, Heard, NotBuilt, Round, Stop, kind};
use crate::shape::ledger::{Kept, Signalled, Time};
use crate::shape::turn::{Head, Item};

/// The decider of a cursor (§4.6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sight;

impl Decider for Sight {
    type Happened = Show;
    type Output = Heard;

    fn reads(show: &Show, _: Time, round: &mut Round<'_>) {
        let principal = round.read::<kind::Principal>(show.credential.clone());
        let found = round.read::<kind::Task>(show.task.clone());
        let (Some((principal, _)), Some(Some(found))) = (principal, found) else {
            return;
        };
        let seat = read::to(found).clone();
        round.read::<kind::Role>(seat.role.clone());
        round.read::<kind::Chain>((principal.clone(), seat.clone(), None));
        round.read::<kind::Head>(seat);
    }

    fn checks(show: &Show, now: Time, round: &mut Round<'_>) -> Result<Heard, Stop> {
        let (principal, _) = round.need::<kind::Principal>(show.credential.clone())?;
        let Some(found) = round.need::<kind::Task>(show.task.clone())? else {
            return Ok(nothing());
        };
        if read::due(found, now) {
            return Err(Stop::NotBuilt(NotBuilt(
                "what falls due on the task: the end at its deadline",
            )));
        }
        let seat = read::to(found);
        let keys = round
            .need::<kind::Role>(seat.role.clone())?
            .as_ref()
            .is_some_and(|role| role.keys);
        if !keys {
            return Err(Stop::NotBuilt(NotBuilt(
                "a cursor of a task at a seat that parties hold: the registration of the agent's \
                 seat that holds it, which no question names",
            )));
        }
        let Some(attending) = task::attends(principal, seat, round)? else {
            return Ok(nothing());
        };
        let held =
            read::custody(found).is_some_and(|custody| on::is(&custody.custodian, principal, seat));
        if !held {
            return Ok(nothing());
        }
        let served = round.need::<kind::Head>(seat.clone())?;
        let Some(at) = served
            .iter()
            .position(|served| served.word == Item::Task && served.fact == show.task)
        else {
            return Ok(nothing());
        };
        let through = u64::try_from(at).map_or(u64::MAX, |at| at.saturating_add(1));
        Ok(turn::heard(Ok(Some(Signalled::Cursor {
            registration: attending.registration().id.clone(),
            seat: seat.clone(),
            position: Head(through),
            kept: Kept { at: now, due: None },
        }))))
    }
}

/// The outcome of a cursor the plane hears and keeps nothing of.
const fn nothing() -> Heard {
    turn::heard(Ok(None))
}
