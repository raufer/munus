// SPDX-License-Identifier: Apache-2.0
//! A cursor (§4.6): a runtime reports that it has shown a seat's head through a position, after
//! the thing was shown. It is a signal: it takes no revision. What the plane keeps is the furthest
//! position the registration reported at the seat, a position and never a mark on the task; a
//! cursor of a task its author does not hold keeps nothing, as the model keeps nothing of it, and
//! is refused nothing. At a seat that parties hold, the registration is the reporter's of the
//! agent's seat that holds it (`task::holding`), and the task is held as that agent's seat.

use crate::admit::task::{self, holding};
use crate::saying::on;
use crate::saying::task as read;
use crate::saying::turn::{self, Show};
use crate::shape::ask::{Decider, Heard, Round, Stop, kind};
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
        if let Some(Some(role)) = round.read::<kind::Role>(seat.role.clone())
            && !role.keys
        {
            holding::reads(principal, &seat, round);
        }
        round.read::<kind::Chain>((principal.clone(), seat.clone(), None));
        round.read::<kind::Holders>(seat.clone());
        round.read::<kind::Head>(seat);
    }

    fn checks(show: &Show, now: Time, round: &mut Round<'_>) -> Result<Heard, Stop> {
        let (principal, _) = round.need::<kind::Principal>(show.credential.clone())?;
        // A signal brings nothing up to date: it reads the task as it stands, past its deadline or
        // not, whose end is the courier's (§1.3, §8.2).
        let Some(found) = round.need::<kind::Task>(show.task.clone())? else {
            return Ok(nothing());
        };
        let seat = read::to(found);
        let keys = round
            .need::<kind::Role>(seat.role.clone())?
            .as_ref()
            .is_some_and(|role| role.keys);
        let (registration, acting) = if keys {
            let Some(attending) = task::attends(principal, seat, round)? else {
                return Ok(nothing());
            };
            (attending.registration(), seat)
        } else {
            let Some(held) = holding::holding(principal, seat, round)? else {
                return Ok(nothing());
            };
            (held.registration, held.seat)
        };
        let held = read::custody(found)
            .is_some_and(|custody| on::is(&custody.custodian, principal, acting));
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
            registration: registration.id.clone(),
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
