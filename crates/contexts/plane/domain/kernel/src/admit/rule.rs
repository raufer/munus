// SPDX-License-Identifier: Apache-2.0
//! A `rule` that declares a role, by the scope's owner (§3.2, §6.1, §8.1).

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::acts::rule::Rule;
use crate::admit::entry::{admitted, entry, refused};
use crate::parties::acting;
use crate::seats::declare;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Time};
use crate::shape::parties::{Author, Principal};
use crate::shape::rules::Scope;

/// Names every read the rule needs once its id is looked up: the chain at the seat it is made
/// as, where it is made as one, the scope's owner, the role as it stands, and the revision its
/// answers are read at.
pub fn reads(made: &Made, rule: &Rule, principal: &Principal, round: &mut Round<'_>) {
    if let Some(seat) = &made.seat {
        round.read::<kind::Chain>((principal.clone(), seat.clone(), None));
    }
    round.read::<kind::Owner>(Scope::Space(made.space.clone()));
    match rule {
        Rule::Role {
            name,
            declaration: _,
        } => {
            round.read::<kind::Role>(name.clone());
        }
    }
    round.read::<kind::Revision>(());
}

/// Makes the rule's checks in §8.1's order and returns its verdict: a rule made as a seat that
/// its author does not attend is refused `not_holder` (§2); the scope's owner acts with no seat
/// (§1.1), and else an act that names no seat is refused `not_holder` (§2); then a role is
/// declared once (§3.2).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a rule made
/// as a seat its author attends, in a capacity, or of a role already declared.
pub fn checks(
    made: &Made,
    rule: &Rule,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    if let Some(seat) = &made.seat {
        let found = round.need::<kind::Chain>((principal.clone(), seat.clone(), None))?;
        if acting::attending(principal, seat, found.as_ref())?.is_none() {
            return Ok(refused("not_holder", None));
        }
        return Err(Stop::NotBuilt(NotBuilt("a rule made by a party as a seat")));
    }
    let owner = round.need::<kind::Owner>(Scope::Space(made.space.clone()))?;
    if owner.as_ref() != Some(principal) {
        return Ok(refused("not_holder", None));
    }
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt("an act in a capacity")));
    }
    let (name, declaration) = match rule {
        Rule::Role { name, declaration } => (name, declaration),
    };
    if round.need::<kind::Role>(name.clone())?.is_some() {
        return Err(Stop::NotBuilt(NotBuilt("a role declared again")));
    }
    let at = *round.need::<kind::Revision>(())?;
    let declared = declare::role(name.clone(), declaration, principal.clone());
    let author = Author::Owner(principal.clone());
    Ok(admitted(
        entry(made, author, at, now, &[]),
        vec![Fact::Role(declared)],
        Vec::new(),
        None,
    ))
}
