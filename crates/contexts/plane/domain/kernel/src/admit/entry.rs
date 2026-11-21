// SPDX-License-Identifier: Apache-2.0
//! The verdict an act's checks end in (§1.1, §8.1, step 6): its entry, stamped with the
//! revision after the one its answers were read at, or its refusal, which makes none.

use alloc::vec::Vec;

use crate::acts::Made;
use crate::ledger::order::next;
use crate::parties::acting;
use crate::parties::capacity::InCapacity;
use crate::shape::ask::{Round, Stop, Verdict, kind};
use crate::shape::ledger::{Bookmark, Effect, Entry, Fact, Id, Name, Outcome, Time};
use crate::shape::machine::{Receipt, Refusal, Values};
use crate::shape::parties::{Author, Principal};
use crate::shape::rules::Scope;
use crate::shape::seats::{Live, Seat};
use crate::shape::turn::Served;

/// Who makes an act that the scope's owner may make in no seat, and any principal as a seat it
/// attends: its author and, made as a seat, that seat with the registration by which its author
/// attends it; or its refusal.
pub type Authored<'m> = Result<(Author, Option<(&'m Seat, Live)>), Verdict>;

/// Returns who makes an act that the scope's owner may make in no seat, and any principal as a
/// seat it attends (§1.1, §2, §12): made as a seat its author does not attend, or in no seat by
/// another than the owner, it is refused `not_holder`.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a chain that is
/// another principal's.
pub fn by_owner_or_seat<'m>(
    made: &'m Made,
    principal: &Principal,
    round: &mut Round<'_>,
) -> Result<Authored<'m>, Stop> {
    let owner = round.need::<kind::Owner>(Scope::Space(made.space.clone()))?;
    match &made.seat {
        Some(seat) => {
            let found = round.need::<kind::Chain>((principal.clone(), seat.clone(), None))?;
            let Some(attending) = acting::attending(principal, seat, found.as_ref())? else {
                return Ok(Err(refused("not_holder", None)));
            };
            let author = attending.author(&InCapacity::Alone);
            Ok(Ok((author, Some((seat, attending.registration().clone())))))
        }
        None if owner.as_ref() == Some(principal) => {
            Ok(Ok((Author::Owner(principal.clone()), None)))
        }
        None => Ok(Err(refused("not_holder", None))),
    }
}

/// The entry an admitted act records (§1.1): it takes the revision after `at`, the one its
/// answers were read at, and states what its act stated.
#[must_use]
pub fn entry(made: &Made, author: Author, at: Bookmark, now: Time, effects: &[&Id]) -> Entry {
    Entry {
        generation: at.generation,
        revision: next(at).revision,
        time: now,
        author,
        act: made.stated.act(),
        declared: made.stated.declared(),
        id: made.id.clone(),
        digest: made.digest.clone(),
        outcome: Outcome::Admitted,
        effects: effects
            .iter()
            .map(|fact| Effect::from((*fact).clone()))
            .collect(),
    }
}

/// The verdict of an act admitted with `entry`, the facts it makes, what it serves and what it
/// answers its author; nothing fell due on its way, it lands no take and nothing follows it, and
/// it moves no budget, no measure and no turn.
#[must_use]
pub fn admitted(
    entry: Entry,
    facts: Vec<Fact>,
    heads: Vec<Served>,
    receipt: Option<Receipt>,
) -> Verdict {
    Verdict {
        due: Vec::new(),
        landed: None,
        act: Ok(entry),
        follows: Vec::new(),
        facts,
        measures: Vec::new(),
        budgets: Vec::new(),
        heads,
        turns: Vec::new(),
        receipt,
        signals: Vec::new(),
    }
}

/// The verdict of an act refused with `code`, under the guard `rule` where one refused it
/// (§8.1): it makes no entry, nothing fell due on its way, and so it carries nothing else.
#[must_use]
pub fn refused(code: &str, rule: Option<&str>) -> Verdict {
    refusal(code, rule, Values::None)
}

/// The verdict of an act refused with `code` where a lookup missed, with the nearest valid values
/// (§8.1): it makes no entry, and nothing fell due on its way.
#[must_use]
pub fn missed(code: &str, nearest: Vec<Name>) -> Verdict {
    refusal(code, None, Values::Nearest(nearest))
}

/// The verdict of a refusal with its code, its rule and the values its case asks for.
fn refusal(code: &str, rule: Option<&str>, values: Values) -> Verdict {
    Verdict {
        due: Vec::new(),
        landed: None,
        act: Err(Refusal {
            code: Name(code.into()),
            rule: rule.map(|rule| Name(rule.into())),
            values,
        }),
        follows: Vec::new(),
        facts: Vec::new(),
        measures: Vec::new(),
        budgets: Vec::new(),
        heads: Vec::new(),
        turns: Vec::new(),
        receipt: None,
        signals: Vec::new(),
    }
}
