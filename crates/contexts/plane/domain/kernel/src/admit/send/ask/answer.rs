// SPDX-License-Identifier: Apache-2.0
//! An `answer` of an ask (§4.3, §4.7, §8.1): made under the member's seat in the expected set, and
//! not under a custody, so it lands no take and is no work under a hold. It counts once for each
//! principal, a later answer replacing its earlier one until the close; it leaves no message, as
//! the table of entries has it. The set is a fact it names, so its close at its deadline is recorded
//! first (step 4), and after the close an answer is recorded as late and counts for nothing. Where
//! an answer meets the line, the set closes in the same step, the plane's `close` right after it,
//! and the asker is told the set's one ending.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::custody::named;
use crate::admit::entry::{admitted, refused, stating};
use crate::admit::owed::{self, set::Named, set::Sight};
use crate::admit::send::sight::Seer;
use crate::admit::task::Order;
use crate::admit::task::set::{self, Recorded};
use crate::parties::capacity::InCapacity;
use crate::saying::ask::{self, Answer};
use crate::saying::set as owing;
use crate::shape::ask::{Round, Stop, Verdict};
use crate::shape::ledger::{Fact, Name, Time};
use crate::shape::parties::Principal;

/// Names every read an answer of an ask needs once its id is looked up: what every act that names a
/// set needs.
pub fn reads(made: &Made, answer: &Answer, principal: &Principal, round: &mut Round<'_>) {
    owed::set::reads(made, principal, &answer.set, round);
}

/// Makes an answer of an ask and returns its verdict (§4.7, §8.1): the seat it is made as, attended
/// (step 3, `not_holder`); what falls due on its registration and on the holds that sight of the
/// set rests on, in the order of their takes (§8.3), then the set's close at its deadline where
/// that has come (step 4; §8.2), an author whose registration ended on the way refused `not_holder`
/// with what fell due on its own holds; a set its author does not see as that seat, refused as an
/// answer of a task it may not read (`not_custodian`; §8.1, "Whose before what"), so that the set's
/// kind is told only to one who sees it; a set of copies, answered on a copy (`answer_a_copy`); a
/// seat that is no member of the expected set (`not_asked`); after the close, its entry stating
/// `late`, its principal kept in the set's tally as late; and else its entry stating its kind, by
/// the member seat, naming the set, its principal's latest answer, and the set's close where it
/// meets the line.
///
/// One made as no seat never comes here: `Admit` sends it to `owner::checks`, the scope's owner's
/// rule.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a set that does
/// not exist, a close on which anything waits, and what falls due on its way that is not built;
/// [`Stop::Fault`] for a set that closes twice.
pub fn checks(
    made: &Made,
    answer: &Answer,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let Named {
        attending,
        at,
        mut fallen,
        found,
    } = match owed::set::named(made, principal, (&answer.set, Sight::Asked), now, round)? {
        Ok(found) => found,
        Err(refusal) => return Ok(refusal),
    };
    let seer = Seer {
        principal,
        space: &made.space,
        seat: attending.seat(),
        at,
        now,
    };
    if !seer.set(&found, &mut fallen, round)? {
        return Ok(fallen.carried(refused("not_custodian", None)));
    }
    if ask::asked(&found).is_none() {
        return Ok(fallen.carried(refused("answer_a_copy", None)));
    }
    if !ask::member(&found, attending.seat()) {
        return Ok(fallen.carried(refused("not_asked", None)));
    }
    let mut order = Order(fallen.after(at));
    let author = attending.author(&InCapacity::Alone);
    if !owing::open(&found) {
        let entry = stating(
            made,
            author,
            named(&Name("late".into())),
            order.next(),
            now,
            &[&answer.set],
        );
        let late = owing::late(found, principal);
        return Ok(fallen.carried(admitted(entry, vec![Fact::Set(late)], Vec::new(), None)));
    }
    let entry = stating(
        made,
        author,
        named(&answer.kind),
        order.next(),
        now,
        &[&answer.set],
    );
    let answered = ask::answered(found, principal, &answer.kind);
    let Some(ending) = owing::closes(&answered, &[]) else {
        return Ok(fallen.carried(admitted(entry, vec![Fact::Set(answered)], Vec::new(), None)));
    };
    let closes = set::close(
        answered,
        ending,
        Recorded::Plane(now),
        &[],
        (now, &fallen.budgets),
        &mut order,
        round,
    )?;
    Ok(fallen.carried(closes.after(entry)))
}
