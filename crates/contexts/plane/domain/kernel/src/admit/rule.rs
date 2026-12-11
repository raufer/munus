// SPDX-License-Identifier: Apache-2.0
//! A `rule` by the scope's owner (§6.1, §8.1): one that declares a role (§3.2), or one that sets
//! lines of §6.7 to other values, in `limit`.

mod limit;

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::acts::rule::Rule;
use crate::admit::due;
use crate::admit::entry::{admitted, by_owner_or_seat, entry, refused};
use crate::seats::declare::{self, Declaration};
use crate::seats::read;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::envelope::Said;
use crate::shape::ledger::{Bookmark, Fact, Name, Time};
use crate::shape::parties::{Author, Principal};
use crate::shape::rules::Scope;
use crate::shape::seats::{Hold, Region};

/// Names every read the rule needs once its id is looked up: the chain at the seat it is made
/// as, where it is made as one, with what falls due on its registration, the scope's owner, the
/// role as it stands where it declares one, and every hold of it where it stands, which an
/// amendment states again, and the revision its answers are read at. A limit reads nothing else:
/// the lines it sets replace the ones in force, whatever they are (§6.7).
pub fn reads(made: &Made, rule: &Rule, principal: &Principal, round: &mut Round<'_>) {
    due::chained(made, principal, round);
    round.read::<kind::Owner>(Scope::Space(made.space.clone()));
    match rule {
        Rule::Role {
            name,
            declaration: _,
        } => {
            if let Some(Some(_)) = round.read::<kind::Role>(name.clone()) {
                round.read::<kind::Overlapping>(every(made, name));
            }
        }
        Rule::Limit { lines: _ } => {}
    }
    round.read::<kind::Revision>(());
}

/// Makes the rule's checks in §8.1's order and returns its verdict: a rule made as a seat that
/// its author does not attend is refused `not_holder` (§2); the scope's owner acts with no seat
/// (§1.1), and else an act that names no seat is refused `not_holder` (§2); what falls due on
/// every registration by which its author attends its seat is recorded first, and an author none
/// of whose registrations survives is refused `not_holder` with those ends (step 4); then a role
/// named as the scope's built-in role is refused `built_in` (§6.1), a role is declared once
/// (§3.2), and a limit is the owner's (`limit::checks`), its verdict carrying what fell due.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a rule in a
/// capacity, and as `limit::checks` for a limit.
pub fn checks(
    made: &Made,
    rule: &Rule,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let (author, attends) = match by_owner_or_seat(made, principal, round)? {
        Ok(authored) => authored,
        Err(refusal) => return Ok(refusal),
    };
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt("an act in a capacity")));
    }
    let owner = round.need::<kind::Owner>(Scope::Space(made.space.clone()))?;
    let (at, fallen) = match due::survived(attends.as_ref(), now, round)? {
        Ok(survived) => survived,
        Err(not_holder) => return Ok(not_holder),
    };
    let owns = owner.as_ref() == Some(principal);
    let stepped = fallen.after(at);
    let verdict = match rule {
        Rule::Role { name, declaration } => role(
            made,
            (name, declaration),
            (author, owns),
            (principal, stepped),
            now,
            round,
        )?,
        Rule::Limit { lines } => limit::checks(made, lines, (author, owns), stepped, now)?,
    };
    Ok(fallen.carried(verdict))
}

/// Returns the region of every seat of the role `name` in the space `made` is in, whose holds an
/// amendment of the role states again.
fn every(made: &Made, name: &Name) -> Region {
    Region::All {
        space: made.space.clone(),
        role: name.clone(),
    }
}

/// The verdict of a rule that declares the role `name`: refused `built_in` where it is the
/// scope's built-in role, `owner`, whatever stands; amended where it stands, by its declarer or
/// the owner, else refused `no_power`; declared where it does not. An amendment states each
/// live hold of the role again beside it, unchanged, so that the step keys each by the role as
/// amended: a lease or a term it changes moves when the hold next falls due (§3.3; §8.2). Its
/// entry takes the place after `at`, after what fell due on its way.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known.
fn role(
    made: &Made,
    (name, declaration): (&Name, &Declaration),
    (author, owns): (Author, bool),
    (principal, at): (&Principal, Bookmark),
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    if name.0 == read::OWNER {
        return Ok(refused("built_in", None));
    }
    if let Some(standing) = round.need::<kind::Role>(name.clone())? {
        if !owns && standing.declarer != *principal {
            return Ok(refused("no_power", None));
        }
        let amended = declare::amended(standing, declaration);
        let held = round.need::<kind::Overlapping>(every(made, name))?;
        let mut facts = vec![Fact::Role(amended)];
        facts.extend(held.iter().filter_map(|hold| match hold {
            Hold::Live(_) => Some(Fact::Hold(hold.clone())),
            Hold::Ended(_) => None,
        }));
        let mut written = entry(made, author, at, now, &[]);
        written.declared.said.push(Said::Name(Name("amend".into())));
        return Ok(admitted(written, facts, Vec::new(), None));
    }
    let declared = declare::role(name.clone(), declaration, principal.clone());
    Ok(admitted(
        entry(made, author, at, now, &[]),
        vec![Fact::Role(declared)],
        Vec::new(),
        None,
    ))
}
