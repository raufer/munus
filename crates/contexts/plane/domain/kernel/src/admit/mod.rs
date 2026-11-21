// SPDX-License-Identifier: Apache-2.0
//! Admission (§8.1): an act's checks in the specification's order, and its verdict.
//!
//! [`Admit`] is the decider of an act, in two halves. Its first half names every read that what
//! is known lets it name: the principal, then the entry under the act's id alone (§8.1, step 2),
//! then all the act needs at once. Its second half makes the checks in the order of §8.1, each
//! read taken with [`Round::need`]: the steps every act shares here, and each act's own in its
//! module, `rule`, `take` and `send`. Each clause it calls lives in its section's folder. Where a
//! lookup misses, [`nearest`] picks the nearest of the values that the section gives as valid.
//!
//! Admission is built in part. A check that an act meets and that is not built stops the act as
//! not built ([`NotBuilt`]), and never passes it: so a vector is out of scope where the kernel
//! cannot yet decide it, and nothing is admitted on a check that nobody made.

mod entry;
pub mod nearest;
mod rule;
mod send;
mod take;

use crate::acts::release::Release;
use crate::acts::revoke::Revoke;
use crate::acts::{Made, Stated};
use crate::shape::ask::{Decider, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::Time;
use crate::shape::parties::Principal;

/// The decider of an act (§8.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Admit;

impl Decider for Admit {
    type Happened = Made;
    type Output = Verdict;

    fn reads(made: &Made, now: Time, round: &mut Round<'_>) {
        let Some((principal, _)) = round.read::<kind::Principal>(made.credential.clone()) else {
            return;
        };
        // §8.1, step 2: once the principal is known, the entry under the act's id, and nothing
        // else, so that the id decides before anything is read for the rest.
        let key = (principal.clone(), made.seat.clone(), made.id.clone());
        if round.read::<kind::Entry>(key).is_none() {
            return;
        }
        match &made.stated {
            Stated::Rule(stated) => rule::reads(made, stated, principal, round),
            Stated::Take(stated) => take::reads(made, stated, principal, round),
            Stated::Send(stated) => send::reads(made, stated, principal, now, round),
            Stated::Release(_) | Stated::Revoke(_) => {}
        }
    }

    fn checks(made: &Made, now: Time, round: &mut Round<'_>) -> Result<Verdict, Stop> {
        let principal = shared(made, round)?;
        match &made.stated {
            Stated::Rule(stated) => rule::checks(made, stated, principal, now, round),
            Stated::Take(stated) => take::checks(made, stated, principal, now, round),
            Stated::Send(stated) => send::checks(made, stated, principal, now, round),
            Stated::Release(Release::Hold(_)) => {
                Err(Stop::NotBuilt(NotBuilt("a release of a hold")))
            }
            Stated::Revoke(Revoke::Hold { hold: _, ground: _ }) => {
                Err(Stop::NotBuilt(NotBuilt("a revoke of a hold")))
            }
        }
    }
}

/// Makes the steps every act shares, and returns the act's principal: the identity seam's
/// answer (§8.1, step 1), and no entry under the act's id (step 2).
fn shared<'a>(made: &Made, round: &mut Round<'a>) -> Result<&'a Principal, Stop> {
    let (principal, _) = round.need::<kind::Principal>(made.credential.clone())?;
    let recorded =
        round.need::<kind::Entry>((principal.clone(), made.seat.clone(), made.id.clone()))?;
    if recorded.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act under an id already recorded",
        )));
    }
    Ok(principal)
}
