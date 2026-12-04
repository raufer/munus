// SPDX-License-Identifier: Apache-2.0
//! Who sees a thread (§4.3, §4.7, §8.3), one rule derived from what the plane already lets a seat
//! do: as the seat an act is made as, a party sees a thread exactly when the plane would let it, as
//! that seat, act on the thread or read it. A task, as its sender's seat; as a seat that may take
//! it, its own or one that holds a hold that covers it; as the seat a custody of it was held as;
//! and as a seat whose role carries the power to witness. A set, as the seat it was sent as; for
//! an ask, as the seat it is served at or a member seat, or one that holds either; for copies, as
//! any seat that sees one of them. A message, as the seat it was said as, a seat it is to or one
//! that holds it, a seat of its audience, and any seat that sees a task it opened or joined.
//!
//! A hold that sight rests on is brought up to date first (§8.1, step 4): one past its lease or
//! term lets nothing be seen, and its end, its author's own fact, is what a refusal carries. Every
//! hold that sight of a thread may rest on is brought up to date, whatever the others give, so
//! that what is recorded does not depend on the order of the clauses.

use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due::{self, Fallen};
use crate::admit::task;
use crate::saying::{ask, on, set as owing, task as read};
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::envelope::Envelope;
use crate::shape::ledger::{Bookmark, Id, Name, Time};
use crate::shape::parties::{Capacity, Party, Principal};
use crate::shape::saying::{Message, Set};
use crate::shape::seats::{Hold, Seat};
use crate::shape::task::Task;

/// The power whose holders may act on every task, and so see it (§6.3, §12).
const WITNESS: &str = "witness";

/// Whether the seat that looks is a task's seat or holds a live hold of it, brought up to date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seated {
    /// It is the task's seat, or holds it.
    At,
    /// It is neither.
    Away,
}

/// Who looks, and when: the principal, the seat it acts as, the revision its answers are read at
/// and the time of the act.
pub struct Seer<'a> {
    /// The principal.
    pub principal: &'a Principal,
    /// The seat it acts as.
    pub seat: &'a Seat,
    /// The revision its answers are read at.
    pub at: Bookmark,
    /// The time of the act.
    pub now: Time,
}

impl Seer<'_> {
    /// Returns whether the seat is `of`, or holds a live hold that covers it once that hold is
    /// brought up to date, adding what falls due on it to `fallen`.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a seat whose
    /// role is not declared.
    fn at(&self, of: &Seat, fallen: &mut Fallen, round: &mut Round<'_>) -> Result<bool, Stop> {
        if self.seat == of {
            return Ok(true);
        }
        let Some(binding) = task::bound(self.principal, self.seat, of, round)?.cloned() else {
            return Ok(false);
        };
        if fallen.ended(&binding.id) {
            return Ok(false);
        }
        if !fallen.holds.iter().any(|hold| held(hold) == &binding.id) {
            let role = task::declared(of, round)?;
            *fallen = due::fallen(
                role,
                &[Hold::Live(binding.clone())],
                core::mem::take(fallen),
                self.at,
                self.now,
                round,
            )?;
        }
        Ok(!fallen.ended(&binding.id))
    }

    /// Returns whether the seat's role carries the power to witness.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where its role is not known.
    fn witnesses(&self, round: &mut Round<'_>) -> Result<bool, Stop> {
        Ok(round
            .need::<kind::Role>(self.seat.role.clone())?
            .as_ref()
            .is_some_and(|role| role.carries.contains(&Name(WITNESS.into()))))
    }

    /// Returns whether the principal held a custody of `found` as the seat, now or before.
    fn held(&self, found: &Task) -> bool {
        read::custody(found)
            .into_iter()
            .chain(
                read::history(found)
                    .formers
                    .iter()
                    .map(|former| &former.custody),
            )
            .any(|custody| on::is(&custody.custodian, self.principal, self.seat))
    }

    /// Returns whether the seat sees the task `found`, where `seated` says whether it is the task's
    /// seat or holds it, brought up to date: as its sender's seat, its own seat or a holder of it, a
    /// former or present custodian, or a witness.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where an answer it rests on is not known.
    pub fn task_by(
        &self,
        found: &Task,
        seated: Seated,
        round: &mut Round<'_>,
    ) -> Result<bool, Stop> {
        let sender = matches!(read::sender(read::envelope(found)), Some(Party::Seat(seat)) if seat == self.seat);
        Ok(sender || seated == Seated::At || self.held(found) || self.witnesses(round)?)
    }

    /// Returns whether the seat sees the task `found`, the hold of its seat brought up to date.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a seat whose
    /// role is not declared.
    pub fn task(
        &self,
        found: &Task,
        fallen: &mut Fallen,
        round: &mut Round<'_>,
    ) -> Result<bool, Stop> {
        let seated = if self.at(read::to(found), fallen, round)? {
            Seated::At
        } else {
            Seated::Away
        };
        self.task_by(found, seated, round)
    }

    /// Returns whether the seat sees each of `found`, in order, every hold of their seats brought
    /// up to date.
    fn tasks(
        &self,
        found: &[Task],
        fallen: &mut Fallen,
        round: &mut Round<'_>,
    ) -> Result<bool, Stop> {
        let mut sees = false;
        for each in found {
            sees |= self.task(each, fallen, round)?;
        }
        Ok(sees)
    }

    /// Returns whether the seat is one of `seats` or holds one, every hold brought up to date.
    fn among(
        &self,
        seats: &[Seat],
        fallen: &mut Fallen,
        round: &mut Round<'_>,
    ) -> Result<bool, Stop> {
        let mut sees = false;
        for seat in seats {
            sees |= self.at(seat, fallen, round)?;
        }
        Ok(sees)
    }

    /// Returns whether the seat sees the set `found`.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a seat whose
    /// role is not declared.
    pub fn set(
        &self,
        found: &Set,
        fallen: &mut Fallen,
        round: &mut Round<'_>,
    ) -> Result<bool, Stop> {
        let sender = owing::sender(found).0 == self.seat;
        let root = owing::root(found).clone();
        let sees = if let Some(asked) = ask::asked(found) {
            let mut seats = asked.expected.clone();
            if let Some(message) = round.need::<kind::Message>(root)? {
                seats.extend(addressed(message));
            }
            self.among(&seats, fallen, round)?
        } else {
            let copies = round.need::<kind::Copies>(root)?.clone();
            self.tasks(&copies, fallen, round)?
        };
        Ok(sender || sees)
    }

    /// Returns whether the seat sees the message `found`.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a seat whose
    /// role is not declared.
    pub fn message(
        &self,
        found: &Message,
        fallen: &mut Fallen,
        round: &mut Round<'_>,
    ) -> Result<bool, Stop> {
        let named = said_or_read(&found.envelope, self.seat);
        let to = self.among(&addressed(found), fallen, round)?;
        let copies = round.need::<kind::Copies>(found.id.clone())?.clone();
        let opened = self.tasks(&copies, fallen, round)?;
        let joined = match joined_to(found, round)? {
            Some(task) => self.task(&task, fallen, round)?,
            None => false,
        };
        Ok(named || to || opened || joined)
    }
}

/// Names the reads that sight of the ask `found` needs, as the seat `made` is made as: its message,
/// and the chain in the capacity of each of its seats, the seat asked once its message is known.
pub fn reads(made: &Made, principal: &Principal, found: &Set, round: &mut Round<'_>) {
    let (Some(seat), Some(asked)) = (&made.seat, ask::asked(found)) else {
        return;
    };
    let mut seats = asked.expected.clone();
    if let Some(Some(message)) = round.read::<kind::Message>(owing::root(found).clone()) {
        seats.extend(addressed(message));
    }
    for of in seats.into_iter().filter(|of| of != seat) {
        round.read::<kind::Role>(of.role.clone());
        round.read::<kind::Chain>((principal.clone(), seat.clone(), Some(Capacity::Seat(of))));
    }
}

/// Returns the id of `hold`.
const fn held(hold: &Hold) -> &Id {
    match hold {
        Hold::Live(live) => &live.id,
        Hold::Ended(ended) => &ended.id,
    }
}

/// Returns the seats `message` is to: one seat, or each seat of a selection.
fn addressed(message: &Message) -> Vec<Seat> {
    match &message.to {
        Party::Seat(seat) => alloc::vec![seat.clone()],
        Party::Selection(selection) => selection.seats.clone(),
        Party::Scope(_) | Party::Plane(_) => Vec::new(),
    }
}

/// Returns whether `seat` is a seat `envelope` names as its author's, or one of its audience.
fn said_or_read(envelope: &Envelope, seat: &Seat) -> bool {
    let is = |party: &Party| matches!(party, Party::Seat(named) if named == seat);
    let from = read::sender(envelope).is_some_and(is);
    from || envelope.audience.parties.iter().any(is)
}

/// Returns the task `message` joined, where it joined one: the task it is about, holding it among
/// the messages that joined it (§4.3).
///
/// # Errors
///
/// [`Stop::Ask`] where the task is not known.
fn joined_to(message: &Message, round: &mut Round<'_>) -> Result<Option<Task>, Stop> {
    let Some(about) = &message.envelope.about else {
        return Ok(None);
    };
    Ok(round
        .need::<kind::Task>(about.fact.clone())?
        .as_ref()
        .filter(|found| read::history(found).joined.contains(&message.id))
        .cloned())
}
