// SPDX-License-Identifier: Apache-2.0
//! The kernel's questions, answered from the driver's space as a store and the seams would
//! answer them: from the state its verdicts folded, the start it was made with, and the ids it
//! has made. Nothing here decides: what counts in a measure is the kernel's own predicate, and
//! a question the state can hold no answer to yet is answered as the state stands.
//!
//! The identity seam answers a credential with the principal of that name. No act that revokes
//! a principal, offers a seat, pulls a turn, opens a door or declares a meter is built, so the
//! state holds none of those, and each is answered as none. A measure over a window is the sum
//! of what the state's verdicts appended to its group, by the kernel's own read of a window,
//! and a budget is as the last verdict that moved it put it. The revision the answers are read at is the last
//! entry's, in the space's one generation.

use kernel::ledger;
use kernel::saying;
use kernel::saying::task;
use kernel::seats::region::{covers, overlaps};
use kernel::shape::act::Act;
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{
    Bookmark, Digest, Entry, Fact, Generation, Grouped, Id, Measure, Name, Revision, Time, Window,
};
use kernel::shape::parties::{Attributes, Author, Capacity, Chain, Party, Principal};
use kernel::shape::rules::Scope;
use kernel::shape::seats::{Ending, Hold, Holder, Live, Region, Seat};
use kernel::shape::task::Task;
use kernel::shape::turn::{Cursor, Turn};

use crate::driver::Fault;
use crate::kernel::Kernel;

/// The ids the driver hands out while one input is decided: the most of each kind that a
/// question asked for, which the space's counts move past once the input is taken.
pub type Handed = std::collections::BTreeMap<String, u32>;

/// Answers `question` from `space` into `into`; `handed` keeps the ids made.
///
/// # Errors
///
/// A [`Fault`] for a question the kernel asks that the driver does not answer.
pub fn answer(
    space: &Kernel,
    handed: &mut Handed,
    question: &Question,
    into: &mut Answers,
) -> Result<(), Fault> {
    let state = &space.state;
    match question {
        Question::Principal(credential) => into.put::<kind::Principal>(
            credential.clone(),
            (Principal(Name(credential.0.clone())), Attributes::new()),
        ),
        Question::Entry(key) => into.put::<kind::Entry>(key.clone(), recorded(space, key)),
        Question::Owner(scope) => into.put::<kind::Owner>(scope.clone(), owner(space, scope)),
        Question::Chain(key) => {
            let (principal, seat, capacity) = key;
            into.put::<kind::Chain>(
                key.clone(),
                chain(space, principal, seat, capacity.as_ref()),
            );
        }
        Question::Hold(id) => into.put::<kind::Hold>(id.clone(), hold(space, id).cloned()),
        Question::Begun(at) => into.put::<kind::Begun>(at.clone(), begun(space, at)),
        Question::Revoked(key) => into.put::<kind::Revoked>(key.clone(), false),
        Question::Offered(key) => into.put::<kind::Offered>(key.clone(), false),
        Question::Holders(seat) => into.put::<kind::Holders>(seat.clone(), holders(space, seat)),
        Question::Overlapping(at) => {
            into.put::<kind::Overlapping>(at.clone(), overlapping(space, at));
        }
        Question::Roles(()) => into.put::<kind::Roles>((), state.roles.keys().cloned().collect()),
        Question::Signal(key) => {
            into.put::<kind::Signal>(key.clone(), state.signals.get(key).map(|kept| kept.at));
        }
        Question::Worked(id) => {
            into.put::<kind::Worked>(id.clone(), state.worked.get(id).copied());
        }
        Question::Held(seat) => into.put::<kind::Held>(seat.clone(), held(space, seat)),
        Question::Role(name) => {
            into.put::<kind::Role>(name.clone(), state.roles.get(name).cloned());
        }
        Question::Rules(key) => into.put::<kind::Rules>(key.clone(), space.start.clauses()),
        Question::Measure(key) => {
            let (measure, group, now) = key;
            let counted =
                counted(space, &measure.name, group, *now).ok_or_else(|| unanswered(question))?;
            into.put::<kind::Measure>(key.clone(), counted);
        }
        Question::Sum(key) => into.put::<kind::Sum>(key.clone(), summed(space, key)),
        Question::Budget(key) => {
            into.put::<kind::Budget>(key.clone(), state.budgets.get(key).cloned());
        }
        Question::Meter(named) => into.put::<kind::Meter>(named.clone(), None),
        Question::Task(id) => into.put::<kind::Task>(id.clone(), found_task(space, id).cloned()),
        Question::Sourced(id) => into.put::<kind::Sourced>(id.clone(), sourced(space, id)),
        Question::Message(id) => into.put::<kind::Message>(id.clone(), message(space, id).cloned()),
        Question::Head(seat) => into.put::<kind::Head>(
            seat.clone(),
            state.heads.get(seat).cloned().unwrap_or_default(),
        ),
        Question::OpenTurn(key) => into.put::<kind::OpenTurn>(key.clone(), open_turn(space, key)),
        Question::Turn(key) => into.put::<kind::Turn>(key.clone(), state.turns.get(key).cloned()),
        Question::Shown(id) => into.put::<kind::Shown>(id.clone(), shown(space, id)),
        Question::Cursor(key) => into.put::<kind::Cursor>(key.clone(), cursor(space, key)),
        Question::Door(id) => into.put::<kind::Door>(id.clone(), None),
        Question::Revision(()) => into.put::<kind::Revision>((), head(space)),
        Question::Made(key) => {
            into.put::<kind::Made>(key.clone(), made(space, handed, &key.0, key.1));
        }
        Question::Epochs(_)
        | Question::Authorization(_)
        | Question::Members(_)
        | Question::Grant(_)
        | Question::Copies(_)
        | Question::Set(_)
        | Question::Gated(_)
        | Question::Waiting(_)
        | Question::Due(_)
        | Question::Hands(_)
        | Question::Live(_)
        | Question::Nearest(_)
        | Question::Condition(_)
        | Question::Digest(_)
        | Question::Draw(_) => return Err(unanswered(question)),
    }
    Ok(())
}

/// The entry recorded under an id by its author, the principal and the seat it named.
fn recorded(
    space: &Kernel,
    (principal, seat, id): &(Principal, Option<Seat>, Id),
) -> Option<Entry> {
    space
        .state
        .entries
        .iter()
        .find(|entry| entry.id == *id && authored(entry, principal, seat.as_ref()))
        .cloned()
}

/// The principal that holds a scope's `owner` seat: the space's owner, named when it was made.
fn owner(space: &Kernel, scope: &Scope) -> Option<Principal> {
    (*scope == Scope::Space(space.start.space.clone())).then(|| space.start.owner.clone())
}

/// One group of a measure over a window, read at a time: the sum the kernel reads off what the
/// state's verdicts appended to it.
fn summed(space: &Kernel, key: &(Measure, Vec<Grouped>, Window, Time)) -> i64 {
    let (measure, group, window, now) = key;
    let rows = space
        .state
        .measures
        .get(&(measure.clone(), group.clone()))
        .map_or(&[][..], Vec::as_slice);
    ledger::measure::summed(rows, *window, *now)
}

/// The chain of holds `principal` acts under as `seat`, in `capacity`: its registration of the
/// seat, and the live binding the seat holds that is the hold named, or is of the seat named (§2).
fn chain(
    space: &Kernel,
    principal: &Principal,
    seat: &Seat,
    capacity: Option<&Capacity>,
) -> Option<Chain> {
    let holder = Holder::Seat(seat.clone());
    let binding = capacity.and_then(|capacity| {
        let mut held = holds(space)
            .filter_map(live)
            .filter(|binding| binding.holder == holder);
        match capacity {
            Capacity::Hold(id) => held.find(|binding| binding.id == *id),
            Capacity::Seat(named) => covering(held, named),
            Capacity::Grant(_) => None,
        }
    });
    registration(space, principal, seat).map(|registration| Chain {
        registration: registration.clone(),
        binding: binding.cloned(),
    })
}

/// The binding among `held` that an act in the capacity of the seat `named` is made under: of those
/// that cover it, the one of exactly that seat, else the one taken first.
fn covering<'a>(held: impl Iterator<Item = &'a Live>, named: &Seat) -> Option<&'a Live> {
    let exact = Region::Seat(named.clone());
    held.filter(|binding| covers(&binding.region, named))
        .min_by_key(|binding| (binding.region != exact, binding.taken))
}

/// The name of a turn that the registration `id`, at the incarnation it now holds, has open at
/// `seat`, where it has one; the first by its name where it has several.
fn open_turn(space: &Kernel, (id, seat): &(Id, Seat)) -> Option<Name> {
    let incarnation = holds(space)
        .filter_map(live)
        .find(|live| live.id == *id)?
        .generation;
    space
        .state
        .turns
        .iter()
        .find_map(|((registration, at, name), turn)| match turn {
            Turn::Open(open)
                if registration == id
                    && *at == incarnation
                    && open.seat == *seat
                    && saying::turn::open(turn, space.now) =>
            {
                Some(name.clone())
            }
            Turn::Open(_) | Turn::Ended(_) => None,
        })
}

/// A registration's two cursors at a seat: taken through, which no signal reports yet, and shown
/// through, the furthest it reported.
fn cursor(space: &Kernel, key: &(Id, Seat)) -> (Option<Cursor>, Option<Cursor>) {
    let shown = space.state.cursors.get(key).map(|position| Cursor {
        generation: head(space).generation,
        position: *position,
    });
    (None, shown)
}

/// The turns that fetched the task `id` since it was last offered again by a redrive, in the order
/// of their pulls of it.
fn shown(space: &Kernel, id: &Id) -> Vec<Turn> {
    let redriven = space
        .state
        .entries
        .iter()
        .filter(|entry| {
            entry.act == Act::Assign && entry.effects.iter().any(|effect| effect.fact == *id)
        })
        .map(|entry| entry.revision)
        .max();
    let mut fetched: Vec<(Revision, Turn)> = space
        .state
        .turns
        .values()
        .filter_map(|turn| {
            saying::turn::fetched(turn)
                .iter()
                .find(|fetched| {
                    fetched.task == *id && redriven.is_none_or(|at| fetched.revision > at)
                })
                .map(|fetched| (fetched.revision, turn.clone()))
        })
        .collect();
    fetched.sort_by_key(|(revision, _)| *revision);
    fetched.into_iter().map(|(_, turn)| turn).collect()
}

/// The live holds that `seat` holds.
fn held(space: &Kernel, seat: &Seat) -> Vec<Hold> {
    let holder = Holder::Seat(seat.clone());
    holds(space)
        .filter(|hold| live(hold).is_some_and(|live| live.holder == holder))
        .cloned()
        .collect()
}

/// The id made for the `n`-th fact of the kind `word` that an input makes: the next past the
/// count of that kind; `handed` keeps the most asked for.
fn made(space: &Kernel, handed: &mut Handed, word: &Name, n: u32) -> Id {
    let made = space.made.get(&word.0).copied().unwrap_or_default();
    let mine = handed.entry(word.0.clone()).or_default();
    *mine = (*mine).max(n);
    Id(format!("{}-{}", word.0, made.saturating_add(u64::from(n))))
}

/// How many holds have begun at the region `at`, that exact region, as the ledger counts them.
fn begun(space: &Kernel, at: &Region) -> u64 {
    let begun = holds(space).filter(|hold| region(hold) == at).count();
    u64::try_from(begun).unwrap_or(u64::MAX)
}

/// The live holds that cover `seat`.
fn holders(space: &Kernel, seat: &Seat) -> Vec<Hold> {
    holds(space)
        .filter(|hold| live(hold).is_some() && covers(region(hold), seat))
        .cloned()
        .collect()
}

/// The holds whose region overlaps `at`, as the store's read by overlap of regions answers it:
/// each live one, and each that lapsed, whose place a `delay` may still hold.
fn overlapping(space: &Kernel, at: &Region) -> Vec<Hold> {
    holds(space)
        .filter(|hold| match hold {
            Hold::Live(_) => true,
            Hold::Ended(ended) => matches!(ended.ending, Ending::Lapse(_)),
        })
        .filter(|hold| overlaps(region(hold), at))
        .cloned()
        .collect()
}

/// A message by its id.
fn message<'a>(space: &'a Kernel, id: &Id) -> Option<&'a kernel::shape::saying::Message> {
    match space.state.facts.get(id) {
        Some(Fact::Message(message)) => Some(message),
        Some(Fact::Role(_) | Fact::Hold(_) | Fact::Task(_) | Fact::Gated(_)) | None => None,
    }
}

/// The fault of a question the driver does not answer.
fn unanswered(question: &Question) -> Fault {
    Fault(format!("the driver answers no question `{question:?}`"))
}

/// Whether an entry is the act of `principal` as `seat`, or as none for the scope's owner.
fn authored(entry: &Entry, principal: &Principal, seat: Option<&Seat>) -> bool {
    match (&entry.author, seat) {
        (
            Author::Principal {
                principal: who,
                seat: as_seat,
                ..
            },
            Some(seat),
        ) => who == principal && as_seat == seat,
        (Author::Owner(who), None) => who == principal,
        (Author::Principal { .. } | Author::Plane(_), None)
        | (Author::Owner(_) | Author::Plane(_), Some(_)) => false,
    }
}

/// Every hold the state holds, live or ended.
fn holds(space: &Kernel) -> impl Iterator<Item = &Hold> {
    space.state.facts.values().filter_map(|fact| match fact {
        Fact::Hold(hold) => Some(hold),
        Fact::Role(_) | Fact::Message(_) | Fact::Task(_) | Fact::Gated(_) => None,
    })
}

/// A hold by its id.
fn hold<'a>(space: &'a Kernel, id: &Id) -> Option<&'a Hold> {
    match space.state.facts.get(id) {
        Some(Fact::Hold(hold)) => Some(hold),
        Some(Fact::Role(_) | Fact::Message(_) | Fact::Task(_) | Fact::Gated(_)) | None => None,
    }
}

/// The tasks a holder has in hand under the hold `id`, whose custody's source it is, in the order
/// of their ids.
fn sourced(space: &Kernel, id: &Id) -> Vec<Task> {
    space
        .state
        .facts
        .values()
        .filter_map(|fact| match fact {
            Fact::Task(found) => Some(found),
            Fact::Role(_) | Fact::Message(_) | Fact::Hold(_) | Fact::Gated(_) => None,
        })
        .filter(|found| task::custody(found).is_some_and(|custody| custody.source == *id))
        .cloned()
        .collect()
}

/// A task by its id.
fn found_task<'a>(space: &'a Kernel, id: &Id) -> Option<&'a Task> {
    match space.state.facts.get(id) {
        Some(Fact::Task(task)) => Some(task),
        Some(Fact::Role(_) | Fact::Message(_) | Fact::Hold(_) | Fact::Gated(_)) | None => None,
    }
}

/// A hold, where it is live.
const fn live(hold: &Hold) -> Option<&Live> {
    match hold {
        Hold::Live(live) => Some(live),
        Hold::Ended(_) => None,
    }
}

/// The seats a hold covers.
const fn region(hold: &Hold) -> &Region {
    match hold {
        Hold::Live(live) => &live.region,
        Hold::Ended(ended) => &ended.region,
    }
}

/// The live registration of `principal` at `seat`: the principal attends it (§2).
#[must_use]
pub fn registration<'a>(space: &'a Kernel, principal: &Principal, seat: &Seat) -> Option<&'a Live> {
    holds(space).filter_map(live).find(|live| {
        live.holder == Holder::Principal(principal.clone()) && covers(&live.region, seat)
    })
}

/// An agent's seat that holds a live binding of `seat`, with a principal that attends it.
#[must_use]
pub fn bound<'a>(space: &'a Kernel, seat: &Seat) -> Option<(&'a Seat, &'a Principal)> {
    holds(space)
        .filter_map(live)
        .filter(|binding| covers(&binding.region, seat))
        .find_map(|binding| match &binding.holder {
            Holder::Seat(agent) => attending(space, agent).map(|principal| (agent, principal)),
            Holder::Principal(_) => None,
        })
}

/// A principal that attends `seat`, by a live registration of it.
#[must_use]
pub fn attending<'a>(space: &'a Kernel, seat: &Seat) -> Option<&'a Principal> {
    holds(space)
        .filter_map(live)
        .filter(|live| covers(&live.region, seat))
        .find_map(|live| match &live.holder {
            Holder::Principal(principal) => Some(principal),
            Holder::Seat(_) => None,
        })
}

/// The place of the last entry in the order: the revision the answers are read at.
fn head(space: &Kernel) -> Bookmark {
    space.state.entries.last().map_or(
        Bookmark {
            generation: Generation(1),
            revision: Revision(0),
        },
        |entry| Bookmark {
            generation: entry.generation,
            revision: entry.revision,
        },
    )
}

/// The count of one group of the measure `name` at `now`, as the store's index would keep it
/// with the kernel's predicates: `repeats`, the unattended tasks from a seat to an address with
/// one content's digest about one fact, opened within its window, where the address is the seat
/// the task is owed to and never its sender, which its envelope also names; `unattended` and
/// `gated`, an address's tasks of each kind. None for a measure or a group it does not keep.
fn counted(space: &Kernel, name: &Name, group: &[Grouped], now: Time) -> Option<i64> {
    let tasks = space.state.facts.values().filter_map(|fact| match fact {
        Fact::Task(task) => Some(task),
        Fact::Role(_) | Fact::Hold(_) | Fact::Message(_) | Fact::Gated(_) => None,
    });
    let count = |found: usize| i64::try_from(found).ok();
    match (name.0.as_str(), group) {
        (
            "repeats",
            [
                Grouped::Party(from),
                Grouped::Party(to),
                Grouped::Digest(content),
                Grouped::About(about),
            ],
        ) => {
            let window = space.start.repeats()?;
            count(
                tasks
                    .filter(|found| {
                        let envelope = task::envelope(found);
                        task::unattended(found)
                            && task::sender(envelope) == Some(from)
                            && *to == Party::Seat(task::to(found).clone())
                            && content_of(space, task::message(found)) == Some(content)
                            && envelope.about.as_ref().map(|about| &about.fact) == about.as_ref()
                            && envelope.lifetime.started.0.saturating_add(window.0) > now.0
                    })
                    .count(),
            )
        }
        ("unattended" | "gated", [Grouped::Party(Party::Seat(seat))]) => count(
            tasks
                .filter(|found| task::to(found) == seat)
                .filter(|found| {
                    if name.0 == "gated" {
                        task::position(found) == task::Position::Gated
                    } else {
                        task::unattended(found)
                    }
                })
                .count(),
        ),
        _ => None,
    }
}

/// The digest of a message's content.
fn content_of<'a>(space: &'a Kernel, message: &Id) -> Option<&'a Digest> {
    match space.state.facts.get(message) {
        Some(Fact::Message(message)) => Some(&message.content),
        Some(Fact::Role(_) | Fact::Hold(_) | Fact::Task(_) | Fact::Gated(_)) | None => None,
    }
}

#[cfg(test)]
mod tests;
