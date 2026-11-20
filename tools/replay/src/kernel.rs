// SPDX-License-Identifier: Apache-2.0
//! The kernel's driver, and the place where the kernel's state is read as the kit reads it.
//!
//! The kernel decides no rule yet and holds no state, so its driver answers every input and
//! every read as not built, in the step's or the read's own words (`act rule`, `signal pull`,
//! `time`, `read task`): against it, no vector passes, and each says what stopped it.
//!
//! # How a later piece adds its part
//!
//! The kit compares an implementation's state through what a party may read of it, after every
//! step. The kernel's state is mapped to those reads by its abstraction function: one function
//! for each kind of read the kit lists, the methods of [`Abstraction`]. Each answers not built
//! until a piece writes it. A piece that gives the kernel the state a kind of read shows:
//!
//! 1. gives [`Kernel`] that state, and its driver's `new` and `step` the inputs it takes, each
//!    answering in the observation's form; an input it has not built stays not built;
//! 2. writes the one method of [`Abstraction`] for that kind, which reads the answer from the
//!    kernel's state in the kit's words, `null` for a thing that does not exist, and leaves
//!    every other method as it is;
//! 3. sees the vectors of its section move from out of scope to passed, or to failed with their
//!    first difference, which is the kernel's to mend.
//!
//! A read is answered from the state the kernel holds and from nothing else, so that a fault
//! in the state is seen at the step that makes it.

use serde_json::{Map, Value};

use crate::driver::{Built, Driver, Fault, Observation};
use crate::form::Query;

/// The kernel's state, as its driver keeps it: nothing yet.
#[derive(Clone, Copy, Debug, Default)]
pub struct Kernel;

/// The abstraction function: how the kernel's state reads as each kind of read of the kit.
/// Each method answers not built until a piece writes it.
pub trait Abstraction {
    /// `{"task": t}`.
    fn task(&self, _task: &Value) -> Built<Value> {
        not_built("task")
    }
    /// `{"set": s}`.
    fn set(&self, _set: &Value) -> Built<Value> {
        not_built("set")
    }
    /// `{"hold": h}`.
    fn hold(&self, _hold: &Value) -> Built<Value> {
        not_built("hold")
    }
    /// `{"gated": g}`.
    fn gated(&self, _gated: &Value) -> Built<Value> {
        not_built("gated")
    }
    /// `{"budget": t, "meter": m}`.
    fn budget(&self, _budget: &Value, _meter: &Value) -> Built<Value> {
        not_built("budget")
    }
    /// `{"head": seat}` or `{"head": {"set": s}}`.
    fn head(&self, _head: &Value) -> Built<Value> {
        not_built("head")
    }
    /// `{"door": h}`.
    fn door(&self, _door: &Value) -> Built<Value> {
        not_built("door")
    }
    /// `{"turn": u, "registration": h, "incarnation": n}`.
    fn turn(&self, _turn: &Value, _registration: &Value, _incarnation: &Value) -> Built<Value> {
        not_built("turn")
    }
    /// `{"seat": s}`.
    fn seat(&self, _seat: &Value) -> Built<Value> {
        not_built("seat")
    }
    /// `{"wakes": s}`.
    fn wakes(&self, _wakes: &Value) -> Built<Value> {
        not_built("wakes")
    }
    /// `{"grant": g}`.
    fn grant(&self, _grant: &Value) -> Built<Value> {
        not_built("grant")
    }
    /// `{"measure": kind, "by": field, "absent": how}`.
    fn measure(&self, _measure: &Value, _by: &Value, _absent: &Value) -> Built<Value> {
        not_built("measure")
    }
    /// `{"record": r}`.
    fn record(&self, _record: &Value) -> Built<Value> {
        not_built("record")
    }
    /// `{"message": m}`.
    fn message(&self, _message: &Value) -> Built<Value> {
        not_built("message")
    }
}

/// A read of a kind not built yet, in the read's own words.
fn not_built(kind: &str) -> Built<Value> {
    Built::NotBuilt(format!("read {kind}"))
}

impl Abstraction for Kernel {}

/// Answers `query` from `state` by the one method of `state`'s abstraction for its kind.
pub fn read(state: &impl Abstraction, query: &Query) -> Built<Value> {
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

/// The kernel's driver.
#[derive(Clone, Copy, Debug, Default)]
pub struct KernelDriver;

impl Driver for KernelDriver {
    type State = Kernel;

    fn new(&mut self, _settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
        Ok(Built::Answered(Kernel))
    }

    fn step(
        &mut self,
        _state: Kernel,
        step: &Map<String, Value>,
    ) -> Result<Built<(Kernel, Observation)>, Fault> {
        Ok(Built::NotBuilt(words(step)))
    }

    fn read(&mut self, state: &Kernel, query: &Query) -> Result<Built<Value>, Fault> {
        Ok(read(state, query))
    }
}
