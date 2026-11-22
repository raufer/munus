// SPDX-License-Identifier: Apache-2.0
//! A pull (§4.6): a runtime fetches what it will show as a turn opens. It is a signal: it takes no
//! revision and lands no take, and its place in the order is the revision it saw. Its checks come
//! in the order that §8.1's table gives a pull: `fetch_unnamed`, `not_holder`, `turn_ended`,
//! `not_held`. What it keeps is the turn, opened or added to; a task that met the line of
//! showings is set aside in place of being shown. At a seat that parties hold, the turn is the
//! puller's registration's of the agent's seat that holds it (`task::holding`), and the tasks it
//! holds there are held as that agent's seat.

use alloc::vec::Vec;

use crate::admit::task::{self, holding};
use crate::saying::on;
use crate::saying::task as read;
use crate::saying::turn::{self, Pull, Pulling};
use crate::shape::ask::{Decider, Heard, NotBuilt, Round, Stop, kind};
use crate::shape::ledger::{Kept, Name, Signalled, Time};
use crate::shape::machine::{Refusal, Values};

/// The decider of a pull (§4.6, §8.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fetch;

impl Decider for Fetch {
    type Happened = Pull;
    type Output = Heard;

    fn reads(pull: &Pull, _: Time, round: &mut Round<'_>) {
        let Some((principal, _)) = round.read::<kind::Principal>(pull.credential.clone()) else {
            return;
        };
        let chain = round.read::<kind::Chain>((principal.clone(), pull.seat.clone(), None));
        let role = round.read::<kind::Role>(pull.seat.role.clone());
        round.read::<kind::Revision>(());
        let registration = match role {
            Some(Some(role)) if !role.keys => {
                holding::reads(principal, &pull.seat, round).map(|holding| holding.registration)
            }
            Some(Some(_) | None) | None => chain
                .and_then(Option::as_ref)
                .map(|chain| &chain.registration),
        };
        if let Some(registration) = registration {
            let key = (
                registration.id.clone(),
                registration.generation,
                pull.turn.clone(),
            );
            round.read::<kind::Turn>(key);
        }
        for id in &pull.fetch {
            turn::read_task(id, round);
        }
    }

    fn checks(pull: &Pull, now: Time, round: &mut Round<'_>) -> Result<Heard, Stop> {
        let (principal, _) = round.need::<kind::Principal>(pull.credential.clone())?;
        if pull.fetch.is_empty() {
            return Ok(refused(turn::Unpulled::FetchUnnamed.code()));
        }
        let Some(role) = round.need::<kind::Role>(pull.seat.role.clone())? else {
            return Ok(refused("not_holder"));
        };
        // At a seat that parties hold the pull is made under the puller's registration of the
        // agent's seat that holds it, and holds its tasks as that seat (§4.6).
        let (registration, acting) = if role.keys {
            let Some(attending) = task::attends(principal, &pull.seat, round)? else {
                return Ok(refused("not_holder"));
            };
            (attending.registration(), &pull.seat)
        } else {
            let Some(held) = holding::holding(principal, &pull.seat, round)? else {
                return Ok(refused("not_holder"));
            };
            (held.registration, held.seat)
        };
        let key = (
            registration.id.clone(),
            registration.generation,
            pull.turn.clone(),
        );
        let found = round.need::<kind::Turn>(key)?.as_ref();
        let mut fetch = Vec::new();
        for id in &pull.fetch {
            // A signal brings nothing up to date: it reads each task as it stands, a task past
            // its deadline among them, whose end is the courier's (§1.3, §8.2).
            let held = match round.need::<kind::Task>(id.clone())? {
                // A task set aside waits with the plane and has no custodian
                // (`saying::custody::aside`), so it is never held.
                Some(task) => {
                    read::to(task) == &pull.seat
                        && read::custody(task)
                            .is_some_and(|custody| on::is(&custody.custodian, principal, acting))
                }
                None => false,
            };
            let showings = match round.need::<kind::Task>(id.clone())? {
                Some(task) if held => turn::read_showings(task, now, round)?,
                Some(_) | None => 0,
            };
            fetch.push((id.clone(), held, showings));
        }
        let at = round.need::<kind::Revision>(())?.revision;
        let pulling = Pulling { turn: found, fetch };
        let pulled = match turn::pulled(
            &pulling,
            (&registration.id, registration.generation),
            (&pull.turn, &pull.seat),
            at,
            now,
        ) {
            Ok(pulled) => pulled,
            Err(why) => return Ok(refused(why.code())),
        };
        if !pulled.aside.is_empty() {
            return Err(Stop::NotBuilt(NotBuilt(
                "a pull of a task at the line of showings: its `aside` served to the scope's \
                 `owner` seat",
            )));
        }
        Ok(turn::heard(Ok(Some(Signalled::Pull {
            registration: registration.id.clone(),
            turn: alloc::boxed::Box::new(pulled.turn),
            kept: Kept { at: now, due: None },
        }))))
    }
}

/// The outcome of a pull refused with `code`: it keeps nothing, and nothing fell due on its way.
fn refused(code: &str) -> Heard {
    turn::heard(Err(Refusal {
        code: Name(code.into()),
        rule: None,
        values: Values::None,
    }))
}
