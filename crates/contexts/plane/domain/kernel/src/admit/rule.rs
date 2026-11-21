// SPDX-License-Identifier: Apache-2.0
//! A `rule` that declares a role, by the scope's owner (§3.2, §6.1, §8.1).

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::acts::rule::Rule;
use crate::admit::entry::{admitted, by_owner_or_seat, entry, refused};
use crate::seats::declare;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Time};
use crate::shape::parties::Principal;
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
    let author = match by_owner_or_seat(made, principal, round)? {
        Ok((author, _)) => author,
        Err(refusal) => return Ok(refusal),
    };
    let owner = round.need::<kind::Owner>(Scope::Space(made.space.clone()))?;
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt("an act in a capacity")));
    }
    let (name, declaration) = match rule {
        Rule::Role { name, declaration } => (name, declaration),
    };
    let at = *round.need::<kind::Revision>(())?;
    if let Some(standing) = round.need::<kind::Role>(name.clone())? {
        if owner.as_ref() != Some(principal) && standing.declarer != *principal {
            return Ok(refused("no_power", None));
        }
        let mut written = entry(made, author, at, now, &[]);
        written
            .declared
            .said
            .push(crate::shape::envelope::Said::Name(
                crate::shape::ledger::Name("amend".into()),
            ));
        return Ok(admitted(
            written,
            vec![Fact::Role(declare::amended(standing, declaration))],
            Vec::new(),
            None,
        ));
    }
    let declared = declare::role(name.clone(), declaration, principal.clone());
    Ok(admitted(
        entry(made, author, at, now, &[]),
        vec![Fact::Role(declared)],
        Vec::new(),
        None,
    ))
}
