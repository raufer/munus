// SPDX-License-Identifier: Apache-2.0
//! A `send` to one seat (§4.2, §4.7, §8.1): its checks in §8.1's order, the seat it is made as,
//! its lookups, what falls due on its author's chain, its shape, its parent and turn, the guards,
//! its budget, its wake, and the work it is under the binding it names (§3.2); and what it opens,
//! a task for each copy at its address. A send about a fact is first decided by `joined`, which
//! says whether it joins a task, and opens none, or opens its own.

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due;
use crate::admit::entry::{admitted, entry, missed, refused};
use crate::admit::nearest::nearest;
use crate::ledger::{budget, meter};
use crate::parties::acting::{self, Attending};
use crate::parties::capacity::{self, InCapacity};
use crate::rules::gate;
use crate::rules::guards::{self, Guard};
use crate::saying::send::{self, Send, Sent};
use crate::saying::{copies, stamp, task};
use crate::seats::work;
use crate::shape::act::Act;
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Budget, Carried, Fact, Grouped, Id, Measure, Name, Outcome, Time};
use crate::shape::machine::{Receipt, Referred};
use crate::shape::parties::{Author, Chain, Principal};
use crate::shape::rules::Scope;
use crate::shape::seats::{Hold, Holder, Role, Seat, Worked};
use crate::shape::task::Task;

/// The words of the kinds of fact whose ids the plane makes for a send.
const MESSAGE: &str = "message";
const TASK: &str = "task";

pub mod approval;
mod gated;
mod joined;
mod pass;
mod under;

/// Names every read the send needs once its id is looked up: the chain at the seat it is made
/// as, in the capacity it names, both roles, the rules that may match, its group of the repeats
/// guard, each meter its budget names that is not built in, the holds of its address, the
/// revision and the ids it makes; then, from those answers, the turn its registration has open
/// at the seat, what its capacity needs, the door of each registration at the address, and the id
/// of each copy past the first where the address's places allow them; and, for a send about a
/// fact, what `joined` needs.
pub fn reads(made: &Made, send: &Send, principal: &Principal, now: Time, round: &mut Round<'_>) {
    let Some(seat) = &made.seat else {
        return;
    };
    if let Some(about) = &send.about {
        joined::reads(made, about, principal, round);
    }
    let chain = round.read::<kind::Chain>((principal.clone(), seat.clone(), made.capacity.clone()));
    let held = round.read::<kind::Role>(seat.role.clone());
    if let (Some(Some(chain)), Some(Some(held))) = (chain, held) {
        due::reads(held, &[Hold::Live(chain.registration.clone())], round);
    }
    match round.read::<kind::Role>(send.to.role.clone()) {
        Some(None) => {
            round.read::<kind::Roles>(());
        }
        Some(Some(addressed)) if !copies::more_than_places(send.copies, addressed.places) => {
            for n in 2..=send.copies {
                round.read::<kind::Made>((Name(TASK.into()), n));
            }
        }
        Some(Some(_)) | None => {}
    }
    let rules = round.read::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send));
    gated::reads(rules, round);
    round.read::<kind::Measure>(repeats(seat, send, now));
    for (named, _) in send
        .budget
        .iter()
        .filter(|(named, _)| !meter::built_in(named))
    {
        round.read::<kind::Meter>(named.clone());
    }
    let holders = round.read::<kind::Holders>(send.to.clone());
    round.read::<kind::Revision>(());
    round.read::<kind::Made>((Name(MESSAGE.into()), 1));
    round.read::<kind::Made>((Name(TASK.into()), 1));
    if let Some(Some(chain)) = chain {
        round.read::<kind::OpenTurn>((chain.registration.id.clone(), seat.clone()));
        lent(made, seat, chain, round);
    }
    for registration in holders.into_iter().flatten().filter_map(registration) {
        round.read::<kind::Door>(registration.clone());
    }
}

/// Makes the send's checks and returns its verdict: the seat it is made as, attended (§2, step
/// 3); what falls due on its author's chain, recorded first and carried whatever follows, an
/// author whose registration ended on the way refused `not_holder` (step 4); its address's role
/// (§3.1); the capacity it names, a live hold of its seat, or refused with the nearest of those it
/// holds (§2; step 5); its shape, its copies against the places of its address (§4.7); its parent
/// and turn by §10's table, and the hold of its parent where it states a budget; the guards in
/// force, of which repeats refuses a message said again while the first is unattended, a message
/// counting once whatever its copies (§6.7); what its budget draws, for every copy, from the
/// nearest budget at or above its parent (§1.5); and no wake owed (§8.4, rule 7). Each of its tasks
/// is stamped with its depth and its nearest budgets. Admitted in the capacity of a binding, it is
/// work under it, which its verdict keeps (§3.2). A send about a fact is first decided by `joined`,
/// and goes on here only where it opens a task of its own.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] at each check of
/// §8.1 that a send meets and that is not built here.
pub fn checks(
    made: &Made,
    send: &Send,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    if let Some(about) = &send.about
        && let Some(decided) = joined::checks(made, send, about, principal, now, round)?
    {
        return Ok(decided);
    }
    let Some(seat) = made.seat.as_ref() else {
        return Ok(refused("not_holder", None));
    };
    let found =
        round.need::<kind::Chain>((principal.clone(), seat.clone(), made.capacity.clone()))?;
    let Some(acting) = acting::attending(principal, seat, found.as_ref())? else {
        return Ok(refused("not_holder", None));
    };
    let lent = capacity::held(&acting, made.capacity.as_ref())?;
    let fallen = due(&acting, lent.as_ref(), now, round)?;
    if fallen.ended(&acting.registration().id) {
        return Ok(fallen.carried(refused("not_holder", None)));
    }
    let lent = lent.filter(|lent| match lent {
        InCapacity::Held {
            named: _,
            binding,
            seat: _,
        } => !fallen.ended(&binding.id),
        InCapacity::Alone => true,
    });
    let decided = decided(made, send, &acting, lent, &fallen, now, round)?;
    Ok(fallen.carried(decided))
}

/// Makes the send's checks after what fell due on its chain, and returns its verdict: the rest of
/// [`checks`], a capacity whose binding ended on the way being no live hold (`capacity_ended`). Its
/// entry takes the place after the revision read: any end on its chain refuses a send, so one that
/// is admitted had nothing fall due on its way.
///
/// # Errors
///
/// As [`checks`].
fn decided(
    made: &Made,
    send: &Send,
    acting: &Attending<'_>,
    lent: Option<InCapacity<'_>>,
    fallen: &due::Fallen,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let not_built = |what: &'static str| Err(Stop::NotBuilt(NotBuilt(what)));
    let seat = acting.seat();
    if round.need::<kind::Role>(send.to.role.clone())?.is_none() {
        let roles = round.need::<kind::Roles>(())?;
        return Ok(missed("undeclared", nearest(&send.to.role, roles)));
    }
    let Some(lent) = lent else {
        return not_held(made, seat, fallen, round);
    };
    if let Some(refusal) = shaped(send, round)? {
        return Ok(refusal);
    }
    let parent = match under::parent(send, acting, now, round)? {
        Ok(parent) => parent,
        Err(refusal) => return Ok(refusal),
    };
    let rules = round.need::<kind::Rules>((Scope::Space(made.space.clone()), Act::Send))?;
    for guard in guards::met(rules).map_err(Stop::NotBuilt)? {
        if let Some(why) = guards::not_built(guard) {
            return Err(Stop::NotBuilt(why));
        }
        if guard == Guard::Repeats
            && guards::past(*round.need::<kind::Measure>(repeats(seat, send, now))?)
        {
            return Ok(refused("repeat", Some(Guard::Repeats.name())));
        }
    }
    let (given, drawn) = match under::drawn(send, parent, round)? {
        Ok(drawn) => drawn,
        Err(refusal) => return Ok(refusal),
    };
    if let Some(waits) = gate::waits(rules).map_err(Stop::NotBuilt)? {
        if send.about.is_some() {
            return not_built("a gated send about a fact, whose pass opens a task about it");
        }
        if send.copies != 1 {
            return not_built("a gated send of several copies, whose pass opens a task for each");
        }
        let author = acting.author(&lent);
        let gating = gated::Gating {
            author,
            waits,
            parent,
            given,
            drawn,
        };
        return gated::admitted_gated(made, send, gating, now, round);
    }
    let holders = round.need::<kind::Holders>(send.to.clone())?;
    for registration in holders.iter().filter_map(registration) {
        if round.need::<kind::Door>(registration.clone())?.is_some() {
            return not_built("a wake, where a registration at the address has a door");
        }
    }
    let author = acting.author(&lent);
    let mut verdict = opened(made, send, seat, author, (parent, given, drawn), now, round)?;
    verdict.worked = worked(&lent, now, round)?;
    Ok(verdict)
}

/// Returns the refusal a send's shape gives, where it gives one (§4.7; §8.1): copies above the
/// places of its address's seat (`more_copies_than_places`).
///
/// # Errors
///
/// [`Stop::Ask`] where the address's role is not known; [`Stop::NotBuilt`] for a send of no
/// copies, for which the model opens nothing and fails; [`Stop::Fault`] for an address whose role is
/// not declared.
fn shaped(send: &Send, round: &mut Round<'_>) -> Result<Option<Verdict>, Stop> {
    if send.copies == 0 {
        return Err(Stop::NotBuilt(NotBuilt(
            "a send of no copies, which opens no task",
        )));
    }
    let Some(addressed) = round.need::<kind::Role>(send.to.role.clone())?.as_ref() else {
        return Err(Stop::Fault(Fault("an address whose role is not declared")));
    };
    Ok(copies::more_than_places(send.copies, addressed.places)
        .then(|| refused("more_copies_than_places", None)))
}

/// What a send is made under, once its checks passed: the task its turn gave it as its parent,
/// the budget each of its tasks is given on each meter, and each budget above at its new numbers.
type Under<'a> = (Option<&'a Task>, Vec<Budget>, Vec<Carried>);

/// Returns the verdict of a send by `author` as `seat` with nothing left to wait for (§4.1, §4.2,
/// §4.7): its entry at the place after the revision read, naming its message and each copy in
/// order; the message; a task waiting at the address for each copy, all under one parent and one
/// stamp, each carrying the budget the send gives, the draw above being their sum; each served to
/// the address's head as a `task`; and its receipt: one task with the outcome recorded, or the
/// copies in order, which record none apart.
///
/// # Errors
///
/// [`Stop::Ask`] where the revision or an id is not known; [`Stop::Fault`] for a send of no copies
/// or a first copy that does not wait.
fn opened(
    made: &Made,
    send: &Send,
    seat: &Seat,
    author: Author,
    (parent, given, drawn): Under<'_>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let at = *round.need::<kind::Revision>(())?;
    let message = round.need::<kind::Made>((Name(MESSAGE.into()), 1))?.clone();
    let ids = made_ids(send.copies, round)?;
    let Some((first, more)) = ids.split_first() else {
        return Err(Stop::Fault(Fault("a send of no copies")));
    };
    let mut carried = drawn;
    for id in &ids {
        carried.extend(
            given
                .iter()
                .map(|one| budget::given(id.clone(), one.clone())),
        );
    }
    let making = Sent {
        act: made.id.clone(),
        author: author.clone(),
        sender: seat.clone(),
        message: message.clone(),
        task: first.clone(),
        budgets: given,
        parent: parent.map(|parent| task::id(parent).clone()),
        stamp: stamp::stamped(parent),
    };
    let opened = send::opened(send, making, now);
    let copied = copies::copied(&opened.task, more).map_err(Stop::Fault)?;
    let mut effects = vec![&message];
    effects.extend(&ids);
    let mut facts = vec![Fact::Message(opened.message), Fact::Task(opened.task)];
    let mut heads = vec![opened.served];
    for (copy, served) in copied {
        facts.push(Fact::Task(copy));
        heads.push(served);
    }
    let receipt = if more.is_empty() {
        Receipt {
            refers: Referred::One(first.clone()),
            outcome: Some(Outcome::Admitted),
        }
    } else {
        Receipt {
            refers: Referred::Several(ids.clone()),
            outcome: None,
        }
    };
    let mut verdict = admitted(
        entry(made, author, at, now, &effects),
        facts,
        heads,
        Some(receipt),
    );
    verdict.budgets = carried;
    Ok(verdict)
}

/// Returns the ids the plane makes for a send's `copies` tasks, in order, each question named at
/// once where it is not known.
///
/// # Errors
///
/// [`Stop::Ask`] where an id is not known.
fn made_ids(copies: u32, round: &mut Round<'_>) -> Result<Vec<Id>, Stop> {
    let named: Vec<Option<Id>> = (1..=copies)
        .map(|n| round.read::<kind::Made>((Name(TASK.into()), n)).cloned())
        .collect();
    named
        .into_iter()
        .collect::<Option<Vec<Id>>>()
        .ok_or(Stop::Ask)
}

/// The key of the send's group of the repeats guard, at `now`: what it says, about what (§6.7).
fn repeats(seat: &Seat, send: &Send, now: Time) -> (Measure, Vec<Grouped>, Time) {
    (
        guards::repeats(),
        guards::group(seat, &send.to, &send.content, send.about.as_ref()),
        now,
    )
}

/// Names the reads that the capacity a send names needs once its chain is known: the role of the
/// binding found, for what falls due on it; or, where none is found and the send is to be refused,
/// the holds its seat does hold.
fn lent(made: &Made, seat: &Seat, chain: &Chain, round: &mut Round<'_>) {
    if made.capacity.is_none() {
        return;
    }
    match &chain.binding {
        Some(binding) => {
            if let Some(Some(role)) =
                round.read::<kind::Role>(crate::seats::region::of(&binding.region).1.clone())
            {
                due::reads(role, &[Hold::Live(binding.clone())], round);
            }
        }
        None => {
            round.read::<kind::Held>(seat.clone());
        }
    }
}

/// Returns what fell due on the send's chain (§8.1, step 4): on its registration of the seat it is
/// made as, by that seat's role, and on the binding it names as its capacity, by its own; each end
/// returns to its seat each task it was the source of custody for.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a lease broken
/// by presence with a silence; [`Stop::Fault`] for a chain whose roles are not declared.
fn due(
    acting: &Attending<'_>,
    lent: Option<&InCapacity<'_>>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<due::Fallen, Stop> {
    let at = *round.need::<kind::Revision>(())?;
    let Some(held) = round.need::<kind::Role>(acting.seat().role.clone())? else {
        return Err(Stop::Fault(Fault(
            "a chain at a seat whose role is not declared",
        )));
    };
    let registration = [Hold::Live(acting.registration().clone())];
    let mut fallen = due::fallen(held, &registration, due::Fallen::default(), at, now, round)?;
    if let Some(InCapacity::Held {
        named: _,
        binding,
        seat: bound,
    }) = lent
    {
        let role = bound_role(bound, round)?;
        let bound = [Hold::Live((*binding).clone())];
        fallen = due::fallen(role, &bound, fallen, at, now, round)?;
    }
    Ok(fallen)
}

/// Returns what the plane keeps of an admitted send in the capacity of a binding, whatever its
/// role's lease: work under it, which breaks the silence of a lease that work breaks (§3.2). A
/// send in no capacity keeps none.
///
/// # Errors
///
/// [`Stop::Ask`] where the binding's role is not known; [`Stop::Fault`] for a capacity at a seat
/// whose role is not declared.
fn worked(lent: &InCapacity<'_>, now: Time, round: &mut Round<'_>) -> Result<Option<Worked>, Stop> {
    match lent {
        InCapacity::Held {
            named: _,
            binding,
            seat,
        } => Ok(Some(work::kept(bound_role(seat, round)?, binding, now))),
        InCapacity::Alone => Ok(None),
    }
}

/// Returns the declaration of the role of the seat a send's capacity binds.
///
/// # Errors
///
/// [`Stop::Ask`] where it is not known; [`Stop::Fault`] for a seat whose role is not declared.
fn bound_role<'r>(bound: &Seat, round: &mut Round<'r>) -> Result<&'r Role, Stop> {
    round
        .need::<kind::Role>(bound.role.clone())?
        .as_ref()
        .ok_or(Stop::Fault(Fault(
            "a capacity at a seat whose role is not declared",
        )))
}

/// Returns the refusal of a send whose capacity is no live hold of the seat it is made as:
/// `capacity_ended`, with the nearest of the holds that seat does hold, those that ended on its
/// way left out (§2; §8.1).
fn not_held(
    made: &Made,
    seat: &Seat,
    fallen: &due::Fallen,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let Some(named) = &made.capacity else {
        return Err(Stop::Fault(Fault(
            "a capacity not held, where the send names none",
        )));
    };
    let held: Vec<Hold> = round
        .need::<kind::Held>(seat.clone())?
        .iter()
        .filter(|hold| match hold {
            Hold::Live(live) => !fallen.ended(&live.id),
            Hold::Ended(_) => true,
        })
        .cloned()
        .collect();
    let valid = capacity::valid(named, seat, &held);
    Ok(missed(
        "capacity_ended",
        nearest(&capacity::missed(named), &valid),
    ))
}

/// Returns the id of a live registration among the holds of an address.
fn registration(hold: &Hold) -> Option<&Id> {
    match hold {
        Hold::Live(live) => match live.holder {
            Holder::Principal(_) => Some(&live.id),
            Holder::Seat(_) => None,
        },
        Hold::Ended(_) => None,
    }
}
