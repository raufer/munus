// SPDX-License-Identifier: Apache-2.0
//! The kernel's driver, and the place where the kernel's state is read as the kit reads it.
//!
//! The driver plays the kernel's caller and its store. For each input it spells the kit's step
//! as the kernel's act ([`spell`]), asks the kernel's decider of an act, [`kernel::admit::Admit`],
//! and answers each round's questions from the space it holds ([`answer`]) until the decider
//! gives its verdict; it folds the verdict into its state with the kernel's own
//! [`kernel::ledger::apply`]; and it spells the verdict as the step's observation ([`observe`]).
//! It makes what a caller makes: an act's id where a step states none, the ids the plane makes
//! for its facts, the time. It decides nothing: every outcome, entry, fact and view is a
//! decider's. An input the kernel's types cannot hold, and a check the kernel meets and has not
//! built, are not built, in the step's own words.
//!
//! A read is answered the same way, by the kernel's decider of a read,
//! [`kernel::project::Project`], over the same state and nothing else, so that a fault in the
//! state is seen at the step that makes it. Every read is a reader's (§8.3): the kit names none,
//! and the driver reads each thing as a party that §8.3 says sees its envelope: "A fact's
//! stakeholders, the parties that its envelope names, always see its envelope." So it reads a
//! task, its budget and its message as its sender, a
//! hold as its holder, a seat and its head as a principal that attends the seat, or, for a seat
//! that parties hold, as a principal that attends the agent's seat that binds it, in the
//! capacity of the seat it reads (§2). The envelope
//! holds every field the kit reads. This is the driver's choice of a reader, and no rule of the
//! kit; a thing that no such party reads is not built.
//!
//! # How the driver grows
//!
//! The kit compares an implementation's state through what a party may read of it, after every
//! step. The kernel's state is mapped to those reads by its abstraction function: one method of
//! [`Abstraction`] for each kind of read the kit lists. Each answers not built until the kernel
//! can show the state it reads. To build one more:
//!
//! 1. give the kernel's state what the read shows, and the driver the inputs that move it, each
//!    spelled in [`spell`]; an input not yet built stays not built;
//! 2. write the one method of [`Abstraction`] for that kind, through the kernel's decider of a
//!    read, in the kit's words in [`observe`], and leave every other method as it is;
//! 3. see the vectors move from out of scope to passed, or to failed at their first
//!    difference, which is the kernel's to mend, and run `--write spec/passed.txt`.

pub mod abstraction;
pub mod answer;
pub mod due;
pub mod observe;
pub mod resource;
pub mod signal;
pub mod spell;
pub mod start;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::marker::PhantomData;

use kernel::acts::Made;
use kernel::admit::Admit;
use kernel::ledger::{self, State};
use kernel::project::{Project, Read, Reader, Seen, Thing};
use kernel::saying::task;
use kernel::shape::ask::{Answers, Asked, Decider, Verdict, decide};
use kernel::shape::ledger::{Fact, Generation, Id, Meter, Name, Time};
use kernel::shape::parties::{Capacity, Credential, Party};
use kernel::shape::seats::{Holder, Region, Seat};
use serde_json::{Map, Value};

use crate::driver::{Built, Driver, Fault, Observation};
use crate::form::Query;
pub use crate::kernel::abstraction::Abstraction;
use crate::kernel::answer::Handed;
use crate::kernel::due::Applies;
use crate::kernel::start::Start;

/// The most rounds a decider is given before the driver gives up on it.
pub const ROUNDS: usize = 16;

/// The kernel's space, as its driver keeps it: where it started, the state its verdicts
/// folded, and, outside the revision, the counts of the ids it has made and of the steps taken.
#[derive(Clone, Debug, PartialEq)]
pub struct Kernel {
    /// Where the space started: its owner and its lines.
    pub start: Start,
    /// The state, the fold of every verdict from the start.
    pub state: State,
    /// The ids made of each kind, by the kind's word.
    pub made: BTreeMap<String, u64>,
    /// The steps taken.
    pub steps: u64,
    /// The ledger's time.
    pub now: Time,
    /// What lies outside the ledger: the tokens runtimes were issued, and the resources.
    pub outside: resource::Outside,
}

/// The kernel's state as a decider of a read `P` reads it: the abstraction function over a
/// space.
#[derive(Debug)]
pub struct Seeing<'a, P> {
    space: &'a Kernel,
    decider: PhantomData<P>,
}

impl<'a, P> Seeing<'a, P> {
    /// The space as `P` reads it.
    #[must_use]
    pub const fn new(space: &'a Kernel) -> Self {
        Self {
            space,
            decider: PhantomData,
        }
    }
}

impl<P: Decider<Happened = Read, Output = Seen>> Seeing<'_, P> {
    /// What `P` lets the thing's stakeholder see of it, spelled as the kit's read of `kind`.
    fn seen(&self, kind: &str, thing: Option<Thing>) -> Result<Built<Value>, Fault> {
        let Some(thing) = thing else {
            return Ok(Built::NotBuilt(format!(
                "read {kind}: a thing that is no `<role>/<point>` or id"
            )));
        };
        let Some(reader) = reader(self.space, &thing) else {
            return Ok(Built::NotBuilt(format!(
                "read {kind}: a thing that no party attends to read"
            )));
        };
        let read = Read { reader, of: thing };
        let mut handed = Handed::new();
        match converse::<P>(&read, self.space, &mut handed)? {
            Built::Answered(seen) => observe::seen(&seen).map(Built::Answered),
            Built::NotBuilt(what) => Ok(Built::NotBuilt(format!("read {kind}: {what}"))),
        }
    }
}

impl<P: Decider<Happened = Read, Output = Seen>> Abstraction for Seeing<'_, P> {
    fn task(&self, task: &Value) -> Result<Built<Value>, Fault> {
        self.seen("task", id(task).map(Thing::Task))
    }
    fn hold(&self, hold: &Value) -> Result<Built<Value>, Fault> {
        self.seen("hold", id(hold).map(Thing::Hold))
    }
    fn head(&self, head: &Value) -> Result<Built<Value>, Fault> {
        self.seen(
            "head",
            spell::seat(head, &self.space.start.space).map(Thing::Head),
        )
    }
    fn seat(&self, seat: &Value) -> Result<Built<Value>, Fault> {
        self.seen(
            "seat",
            spell::seat(seat, &self.space.start.space).map(Thing::Seat),
        )
    }
    fn message(&self, message: &Value) -> Result<Built<Value>, Fault> {
        self.seen("message", id(message).map(Thing::Message))
    }
    fn budget(&self, budget: &Value, meter: &Value) -> Result<Built<Value>, Fault> {
        let meter = meter.as_str().map(|named| Meter(Name(named.to_owned())));
        self.seen(
            "budget",
            id(budget)
                .zip(meter)
                .map(|(task, meter)| Thing::Budget(task, meter)),
        )
    }
    fn turn(
        &self,
        turn: &Value,
        registration: &Value,
        incarnation: &Value,
    ) -> Result<Built<Value>, Fault> {
        let name = turn.as_str().map(|name| Name(name.to_owned()));
        let incarnation = incarnation.as_u64().map(Generation);
        self.seen(
            "turn",
            id(registration).zip(incarnation).zip(name).map(
                |((registration, incarnation), name)| Thing::Turn(registration, incarnation, name),
            ),
        )
    }
}

/// The id a query names.
fn id(value: &Value) -> Option<Id> {
    value.as_str().map(|text| Id(text.to_owned()))
}

/// The party that reads `thing`: one of its stakeholders, as the module says.
fn reader(space: &Kernel, thing: &Thing) -> Option<Reader> {
    let as_seat = |seat: &Seat| match answer::attending(space, seat) {
        Some(principal) => Some(Reader {
            credential: Credential(principal.0.0.clone()),
            seat: seat.clone(),
            capacity: None,
        }),
        None => answer::bound(space, seat).map(|(agent, principal)| Reader {
            credential: Credential(principal.0.0.clone()),
            seat: agent.clone(),
            capacity: Some(Capacity::Seat(seat.clone())),
        }),
    };
    let sender = |envelope| match task::sender(envelope) {
        Some(Party::Seat(seat)) => as_seat(seat),
        Some(Party::Selection(_) | Party::Scope(_) | Party::Plane(_)) | None => None,
    };
    match thing {
        Thing::Seat(seat) | Thing::Head(seat) => as_seat(seat),
        // A turn is read by the holder of the registration that pulled it, as that hold is.
        Thing::Turn(registration, _, _) => reader(space, &Thing::Hold(registration.clone())),
        Thing::Hold(id) | Thing::Task(id) | Thing::Message(id) | Thing::Budget(id, _) => {
            match space.state.facts.get(id)? {
                Fact::Task(found) => sender(task::envelope(found)),
                Fact::Message(message) => sender(&message.envelope),
                Fact::Hold(hold) => {
                    let (holder, region) = kernel::seats::read::held(hold);
                    match (holder, region) {
                        (Holder::Principal(principal), Region::Seat(seat)) => Some(Reader {
                            credential: Credential(principal.0.0.clone()),
                            seat: seat.clone(),
                            capacity: None,
                        }),
                        (
                            Holder::Principal(principal),
                            Region::Prefix {
                                space,
                                role,
                                prefix,
                            },
                        ) => Some(Reader {
                            credential: Credential(principal.0.0.clone()),
                            seat: Seat {
                                space: space.clone(),
                                role: role.clone(),
                                point: prefix.clone(),
                            },
                            capacity: None,
                        }),
                        (Holder::Seat(seat), _) => as_seat(seat),
                        (Holder::Principal(_), Region::Interval { .. } | Region::All { .. }) => {
                            None
                        }
                    }
                }
                Fact::Role(_) => None,
            }
        }
    }
}

/// Calls the decider `D` until it gives its output, answering each round's questions from
/// `space`.
///
/// # Errors
///
/// A [`Fault`] where the decider's answers do not fit together, it asks what the driver does not
/// answer, or it gives no output in [`ROUNDS`] rounds.
pub fn converse<D: Decider>(
    happened: &D::Happened,
    space: &Kernel,
    handed: &mut Handed,
) -> Result<Built<D::Output>, Fault> {
    applying::<D>(happened, space, handed, Applies::Nothing)
}

/// Calls the decider `D` as [`converse`] does, where it applies itself what falls due on the holds
/// `applies` says, so that the driver stops it only for what else is due.
///
/// # Errors
///
/// As [`converse`].
pub fn applying<D: Decider>(
    happened: &D::Happened,
    space: &Kernel,
    handed: &mut Handed,
    applies: Applies,
) -> Result<Built<D::Output>, Fault> {
    let mut known = Answers::default();
    for _ in 0..ROUNDS {
        match decide::<D>(happened, space.now, &known).map_err(|fault| Fault(fault.0.to_owned()))? {
            Asked::Output(output) => return Ok(Built::Answered(output)),
            Asked::NotBuilt(what) => return Ok(Built::NotBuilt(what.0.to_owned())),
            Asked::Questions(questions) => {
                for question in &questions {
                    answer::answer(space, handed, question, &mut known)?;
                    if let Some(what) = due::unapplied(space, question, &known, applies) {
                        return Ok(Built::NotBuilt(what.to_owned()));
                    }
                }
            }
        }
    }
    Err(Fault(format!(
        "the decider gave no output in {ROUNDS} rounds"
    )))
}

/// Answers `query` from `state` by the one method of `state`'s abstraction for its kind.
///
/// # Errors
///
/// A [`Fault`] where the kernel's answers do not fit together.
pub fn read(state: &impl Abstraction, query: &Query) -> Result<Built<Value>, Fault> {
    match query {
        Query::Task(task) => state.task(task),
        Query::Set(set) => state.set(set),
        Query::Hold(hold) => state.hold(hold),
        Query::Gated(gated) => state.gated(gated),
        Query::Budget { budget, meter } => state.budget(budget, meter),
        Query::Head(head) => state.head(head),
        Query::Door(door) => state.door(door),
        Query::Turn {
            turn,
            registration,
            incarnation,
        } => state.turn(turn, registration, incarnation),
        Query::Seat(seat) => state.seat(seat),
        Query::Wakes(wakes) => state.wakes(wakes),
        Query::Grant(grant) => state.grant(grant),
        Query::Measure {
            measure,
            by,
            absent,
        } => state.measure(measure, by, absent),
        Query::Record(record) => state.record(record),
        Query::Message(message) => state.message(message),
    }
}

/// A step's input in its own words: `act <act>`, `signal <signal>`, `read <kind>` for a read
/// that is a step (one that is refused), or what it does.
#[must_use]
pub fn words(step: &Map<String, Value>) -> String {
    let field = |key: &str| step.get(key).and_then(Value::as_str).unwrap_or_default();
    match field("do") {
        "act" => format!("act {}", field("act")),
        "signal" => format!("signal {}", field("signal")),
        "read" => step
            .get("read")
            .cloned()
            .and_then(|query| Query::try_from(query).ok())
            .map_or_else(
                || "read".to_owned(),
                |query| format!("read {}", query.kind()),
            ),
        other => other.to_owned(),
    }
}

/// Makes a fresh space under `settings`.
///
/// # Errors
///
/// None yet: a fault is kept for a driver that cannot make one.
pub fn new(settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
    Ok(match Start::new(settings) {
        Built::Answered(start) => Built::Answered(Kernel {
            start,
            state: State::default(),
            made: BTreeMap::new(),
            steps: 0,
            now: Time(0),
            outside: resource::Outside::default(),
        }),
        Built::NotBuilt(what) => Built::NotBuilt(what),
    })
}

/// Returns the verdict that the decider of an act `A` gives one step over `space`, with the
/// ids it was handed, and applies nothing.
///
/// # Errors
///
/// A [`Fault`] where the kernel's answers do not fit together.
pub fn verdict<A: Decider<Happened = Made, Output = Verdict>>(
    space: &Kernel,
    step: &Map<String, Value>,
) -> Result<Built<(Verdict, Handed)>, Fault> {
    let id = format!("act-{}", space.steps.saturating_add(1));
    let made = match spell::made(step, &space.start.space, &id) {
        Built::Answered(made) => made,
        Built::NotBuilt(what) => return Ok(Built::NotBuilt(what)),
    };
    if let Some(what) = differs(space, &made) {
        return Ok(Built::NotBuilt(format!("{}: {what}", words(step))));
    }
    let mut handed = Handed::new();
    let applies = Applies::of(&made.stated);
    Ok(match applying::<A>(&made, space, &mut handed, applies)? {
        Built::Answered(verdict) => Built::Answered((verdict, handed)),
        Built::NotBuilt(what) => Built::NotBuilt(format!("{}: {what}", words(step))),
    })
}

/// Returns why the vector stops where the text forbids what the model does and the kernel follows
/// the text, in words that name the clause; none elsewhere.
///
/// An `attend` made as a seat that parties hold: a principal acts only as a seat it attends, and
/// the act is refused `not_holder` (§2); the model finds the agent's seat whose turn it is by
/// searching for it, and records the attend as admitted. And an act on a task at an agent's seat
/// other than the one it is made as, which its principal also attends: the act is made as the seat
/// it names (§2), which neither holds the task nor binds its seat, and is refused; the model makes
/// it as the task's own seat, and records it admitted there.
fn differs(space: &Kernel, made: &Made) -> Option<&'static str> {
    use kernel::acts::{Releasing, Stated, Taking};
    let seat = made.seat.as_ref()?;
    let task = match &made.stated {
        Stated::Attend(_) => {
            let role = space.state.roles.get(&seat.role)?;
            return (!role.keys).then_some(
                "an `attend` made as a seat that parties hold, where the text refuses it and the \
                 model makes it as the agent's seat whose turn it is (§2)",
            );
        }
        Stated::Take(Taking::Task(task) | Taking::Amendment(task))
        | Stated::Answer(task)
        | Stated::Release(Releasing::Task(task))
        | Stated::Report(kernel::saying::on::Report {
            task,
            completion: _,
        })
        | Stated::Refuse(kernel::saying::on::Refuse { task, reason: _ }) => task,
        Stated::Rule(_)
        | Stated::Take(Taking::Seat(_))
        | Stated::Send(_)
        | Stated::Cancel(_)
        | Stated::Amend(_)
        | Stated::Witness(_)
        | Stated::Assign(_)
        | Stated::Release(Releasing::Hold(_))
        | Stated::Revoke(_) => return None,
    };
    let Some(Fact::Task(found)) = space.state.facts.get(task) else {
        return None;
    };
    let to = kernel::saying::task::to(found);
    let principal = kernel::shape::parties::Principal(Name(made.credential.0.clone()));
    let elsewhere = to != seat
        && space
            .state
            .roles
            .get(&to.role)
            .is_some_and(|role| role.keys)
        && answer::registration(space, &principal, to).is_some();
    elsewhere.then_some(
        "an act on a task at another agent's seat its principal attends, made as the seat it \
         names, where the text refuses it and the model makes it as the task's seat (§2)",
    )
}

/// Takes one step through the decider of an act `A`, and returns the space it leaves and its
/// observation: the verdict folded into the state by the kernel's own `apply`, and nothing else
/// but the counts of the ids made and of the steps, which stand outside the revision.
///
/// # Errors
///
/// A [`Fault`] where the kernel's answers do not fit together, or its verdict cannot be spelled.
pub fn step<A: Decider<Happened = Made, Output = Verdict>>(
    mut space: Kernel,
    step: &Map<String, Value>,
) -> Result<Built<(Kernel, Observation)>, Fault> {
    let (verdict, handed) = match verdict::<A>(&space, step)? {
        Built::Answered(decided) => decided,
        Built::NotBuilt(what) => return Ok(Built::NotBuilt(what)),
    };
    let observed = observe::observation(&verdict)?;
    for (kind, most) in handed {
        let made = space.made.entry(kind).or_default();
        *made = made.saturating_add(u64::from(most));
    }
    space.steps = space.steps.saturating_add(1);
    space.state = ledger::apply(space.state, &verdict);
    Ok(Built::Answered((space, observed)))
}

/// The kernel's driver: its decider of an act and of a read, the kernel's own.
#[derive(Clone, Copy, Debug, Default)]
pub struct KernelDriver;

impl Driver for KernelDriver {
    type State = Kernel;

    fn new(&mut self, settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
        new(settings)
    }

    fn step(
        &mut self,
        space: Kernel,
        input: &Map<String, Value>,
    ) -> Result<Built<(Kernel, Observation)>, Fault> {
        if let Some(moved) = due::time(&space, input) {
            return Ok(moved);
        }
        if let Some(heard) = signal::step(&space, input) {
            return heard.map(issued);
        }
        if let Some(shown) = resource::step(&space, input) {
            return Ok(shown);
        }
        step::<Admit>(space, input).map(issued)
    }

    fn read(&mut self, space: &Kernel, query: &Query) -> Result<Built<Value>, Fault> {
        read(&Seeing::<Project>::new(space), query)
    }
}

/// Returns a step's outcome with the tokens its state now issues recorded outside the ledger, as
/// each runtime keeps the one last issued to it.
fn issued(taken: Built<(Kernel, Observation)>) -> Built<(Kernel, Observation)> {
    match taken {
        Built::Answered((mut space, observed)) => {
            resource::issue(&mut space);
            Built::Answered((space, observed))
        }
        Built::NotBuilt(what) => Built::NotBuilt(what),
    }
}
