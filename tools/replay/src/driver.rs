// SPDX-License-Identifier: Apache-2.0
//! The driver: the one part that knows an implementation, in three calls. `new` makes a fresh
//! space under the head's settings; `step` applies one step and returns the new state and the
//! observation; `read` answers one read, `null` for a thing that does not exist. The state is
//! whatever the driver likes, and the replayer only passes it back.
//!
//! An implementation built piece by piece answers what it has not built yet as not built:
//! [`Built::NotBuilt`], with what it has not built in the step's or the read's own words, such
//! as `signal pull` or `read turn`. That is a value of the driver's contract, not a fault: the
//! replayer stops the vector and counts it out of scope. A driver answers not built only for an
//! input or a read it has not built at all; one built in part answers as it can, and the
//! comparison decides. A [`Fault`] is the driver failing to take a step, and fails the vector.

use serde_json::{Map, Value};

use crate::form::Query;

/// What a driver answers: what was asked, or that it has not built it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Built<T> {
    /// The answer.
    Answered(T),
    /// It has not built this input or read: what, in the step's or the read's own words.
    NotBuilt(String),
}

/// What a step gives: `{"outcome", "refusal"?, "receipt"?, "entries"}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    /// `admitted`, `gated` or `refused` for an act; `ok` or `refused` for any other step.
    pub outcome: String,
    /// The refusal, for a refused step.
    pub refusal: Option<Value>,
    /// What the act answers its author.
    pub receipt: Option<Value>,
    /// Every entry the step appended, in order.
    pub entries: Vec<Value>,
}

/// The driver could not take a step or give a read; the text says why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault(pub String);

/// The three calls an implementation answers.
pub trait Driver {
    /// The space, as the driver keeps it.
    type State;

    /// Makes a fresh space whose settings are the specification's defaults, overlaid by
    /// `settings`, which hold only what differs from them.
    ///
    /// # Errors
    ///
    /// A [`Fault`] when the driver cannot make one.
    #[expect(
        clippy::wrong_self_convention,
        reason = "the kit's page names the driver's three calls `new`, `step` and `read`, and a driver keeps what it needs in itself"
    )]
    fn new(&mut self, settings: &Map<String, Value>) -> Result<Built<Self::State>, Fault>;

    /// Applies one step, its input with every name replaced by what it stands for, and returns
    /// the state it leaves and its observation. A refused step returns the state the refusal
    /// leaves.
    ///
    /// # Errors
    ///
    /// A [`Fault`] when the driver cannot take the step.
    fn step(
        &mut self,
        state: Self::State,
        step: &Map<String, Value>,
    ) -> Result<Built<(Self::State, Observation)>, Fault>;

    /// Answers one read: `null` for a thing that does not exist.
    ///
    /// # Errors
    ///
    /// A [`Fault`] when the driver cannot give the read.
    fn read(&mut self, state: &Self::State, query: &Query) -> Result<Built<Value>, Fault>;
}
