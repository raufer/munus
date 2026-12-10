// SPDX-License-Identifier: Apache-2.0
//! A pull (§4.6): a runtime fetches what it will show as a turn opens. It is a signal: it takes no
//! revision and lands no take, and its place in the order is the revision it saw. Its checks come
//! in the order that §8.1's table gives a pull: `fetch_unnamed`, `not_holder`, `turn_ended`,
//! `not_held`. A pull is made as the agent's seat it names, as every act is (§2): its turn is that
//! seat's registration's, and a task it fetches is held where it is at the seat pulled at, in the
//! puller's custody, as a seat that registration covers. What it keeps is the turn, opened or added
//! to, with the tasks in the order of the seat's head; a task that met the line of showings is set
//! aside in place of being shown.

use alloc::vec::Vec;

use crate::admit::task;
use crate::saying::task as read;
use crate::saying::turn::{self, Pull, Pulling};
use crate::seats::region;
use crate::shape::ask::{Decider, Heard, NotBuilt, Round, Stop, kind};
use crate::shape::ledger::{Kept, Name, Signalled, Time};
use crate::shape::machine::{Refusal, Values};
use crate::shape::parties::Principal;
use crate::shape::seats::{Live, Seat};
use crate::shape::task::{Custodian, Task};

/// Returns whether `task` is one that `principal` holds at the seat `at`, as a seat that its
/// `registration` covers (§4.6): so it is open, in custody, and neither taken back nor taken by
/// another. What a pull may fetch, and what a turn's showing of it rests on while it stands.
#[must_use]
pub fn held(task: &Task, at: &Seat, principal: &Principal, registration: &Live) -> bool {
    read::to(task) == at
        && read::custody(task).is_some_and(|custody| {
            let (taker, seat) = match &custody.custodian {
                Custodian::Runtime(runtime) => (&runtime.principal, &runtime.seat),
                Custodian::Seat { seat, principal } => (principal, seat),
            };
            taker == principal && region::covers(&registration.region, seat)
        })
}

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
        round.read::<kind::Role>(pull.seat.role.clone());
        round.read::<kind::Holders>(pull.seat.clone());
        round.read::<kind::Revision>(());
        round.read::<kind::Head>(pull.at.clone());
        if let Some(Some(chain)) = chain {
            let key = (
                chain.registration.id.clone(),
                chain.registration.generation,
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
        // A pull is made as an agent's seat its author attends (§2, §4.6): a seat that parties hold
        // is never made as, and its turn is that seat's registration's.
        let Some(role) = round.need::<kind::Role>(pull.seat.role.clone())? else {
            return Ok(refused("not_holder"));
        };
        if !role.keys {
            return Ok(refused("not_holder"));
        }
        let Some(attending) = task::attends(principal, &pull.seat, round)? else {
            return Ok(refused("not_holder"));
        };
        let registration = attending.registration();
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
                Some(task) => held(task, &pull.at, principal, registration),
                None => false,
            };
            let showings = match round.need::<kind::Task>(id.clone())? {
                Some(task) if held => turn::read_showings(task, now, round)?,
                Some(_) | None => 0,
            };
            fetch.push((id.clone(), held, showings));
        }
        let at = round.need::<kind::Revision>(())?.revision;
        let head = round.need::<kind::Head>(pull.at.clone())?;
        let pulling = Pulling {
            turn: found,
            fetch,
            head,
        };
        let pulled = match turn::pulled(
            &pulling,
            (&registration.id, registration.generation),
            &pull.turn,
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
