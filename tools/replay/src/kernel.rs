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
//! task and its message as its sender, a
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

pub mod answer;
pub mod observe;
pub mod spell;
pub mod start;

use std::collections::BTreeMap;
use std::marker::PhantomData;

use kernel::acts::Made;
use kernel::admit::Admit;
use kernel::ledger::{self, State};
use kernel::project::{Project, Read, Reader, Seen, Thing};
use kernel::saying::task;
use kernel::shape::ask::{Answers, Asked, Decider, Verdict, decide};
use kernel::shape::ledger::{Fact, Id, Time};
use kernel::shape::parties::{Capacity, Credential, Party};
use kernel::shape::seats::{Holder, Region, Seat};
use serde_json::{Map, Value};

use crate::driver::{Built, Driver, Fault, Observation};
use crate::form::Query;
use crate::kernel::answer::Handed;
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
}

/// The abstraction function: how the kernel's state reads as each kind of read of the kit.
/// Each method answers not built until it is written.
pub trait Abstraction {
    /// `{"task": t}`.
    ///
    /// # Errors
    ///
    /// A [`Fault`] where the kernel's answers do not fit together.
    fn task(&self, _task: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("task"))
    }
    /// `{"set": s}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn set(&self, _set: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("set"))
    }
    /// `{"hold": h}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn hold(&self, _hold: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("hold"))
    }
    /// `{"gated": g}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn gated(&self, _gated: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("gated"))
    }
    /// `{"budget": t, "meter": m}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn budget(&self, _budget: &Value, _meter: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("budget"))
    }
    /// `{"head": seat}` or `{"head": {"set": s}}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn head(&self, _head: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("head"))
    }
    /// `{"door": h}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn door(&self, _door: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("door"))
    }
    /// `{"turn": u, "registration": h, "incarnation": n}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn turn(
        &self,
        _turn: &Value,
        _registration: &Value,
        _incarnation: &Value,
    ) -> Result<Built<Value>, Fault> {
        Ok(not_built("turn"))
    }
    /// `{"seat": s}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn seat(&self, _seat: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("seat"))
    }
    /// `{"wakes": s}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn wakes(&self, _wakes: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("wakes"))
    }
    /// `{"grant": g}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn grant(&self, _grant: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("grant"))
    }
    /// `{"measure": kind, "by": field, "absent": how}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn measure(
        &self,
        _measure: &Value,
        _by: &Value,
        _absent: &Value,
    ) -> Result<Built<Value>, Fault> {
        Ok(not_built("measure"))
    }
    /// `{"record": r}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn record(&self, _record: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("record"))
    }
    /// `{"message": m}`.
    ///
    /// # Errors
    ///
    /// As [`Abstraction::task`].
    fn message(&self, _message: &Value) -> Result<Built<Value>, Fault> {
        Ok(not_built("message"))
    }
}

/// A read of a kind not built yet, in the read's own words.
fn not_built(kind: &str) -> Built<Value> {
    Built::NotBuilt(format!("read {kind}"))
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
        Thing::Hold(id) | Thing::Task(id) | Thing::Message(id) => {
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
                        (Holder::Seat(seat), _) => as_seat(seat),
                        (
                            Holder::Principal(_),
                            Region::Prefix { .. } | Region::Interval { .. } | Region::All { .. },
                        ) => None,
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
    let mut known = Answers::default();
    for _ in 0..ROUNDS {
        match decide::<D>(happened, space.now, &known).map_err(|fault| Fault(fault.0.to_owned()))? {
            Asked::Output(output) => return Ok(Built::Answered(output)),
            Asked::NotBuilt(what) => return Ok(Built::NotBuilt(what.0.to_owned())),
            Asked::Questions(questions) => {
                for question in &questions {
                    answer::answer(space, handed, question, &mut known)?;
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
    let mut handed = Handed::new();
    Ok(match converse::<A>(&made, space, &mut handed)? {
        Built::Answered(verdict) => Built::Answered((verdict, handed)),
        Built::NotBuilt(what) => Built::NotBuilt(format!("{}: {what}", words(step))),
    })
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
        step::<Admit>(space, input)
    }

    fn read(&mut self, space: &Kernel, query: &Query) -> Result<Built<Value>, Fault> {
        read(&Seeing::<Project>::new(space), query)
    }
}
