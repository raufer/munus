// SPDX-License-Identifier: Apache-2.0
//! Rules (§6): scopes and their rulebooks, norms, layers and epochs, clauses, and the parties
//! that witness and judge.

use alloc::vec::Vec;

use crate::shape::ledger::{Generation, Id, Measure, Name, Space, Time};
use crate::shape::machine::Grade;
use crate::shape::parties::{Party, Principal};
use crate::shape::seats::Holder;

/// A scope with a rulebook (§6.1). Scopes nest.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    /// The installation.
    Installation(Installation),
    /// A space.
    Space(Space),
    /// A compartment of a space.
    Compartment(Compartment),
    /// An enactment of a protocol.
    Enactment(Enactment),
}

/// **installation**: one deployment of the plane (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Installation(pub Name);

/// **compartment**: a named scope inside a space (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Compartment {
    /// The space it is inside.
    pub space: Space,
    /// Its name.
    pub name: Name,
}

/// **enactment**: one run of a protocol under one key (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Enactment {
    /// The space it runs in.
    pub space: Space,
    /// The protocol.
    pub protocol: Name,
    /// The key.
    pub key: Name,
}

/// **protocol**: a named bundle of norms with roles as its parameters, declared as data
/// (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Protocol {
    /// Its declared name.
    pub name: Name,
    /// The roles that are its parameters.
    pub roles: Vec<Name>,
}

/// **rulebook**: everything declared for one scope, at every layer (§12), at its epoch.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rulebook {
    /// The scope.
    pub scope: Scope,
    /// The epoch in force.
    pub epoch: Epoch,
}

/// **owner**: the holder of a scope's `owner` seat (§12); the installation's is its
/// operator.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Owner {
    /// The scope.
    pub scope: Scope,
    /// Who holds its `owner` seat.
    pub holder: Holder,
}

/// A layer of rules, defined by who writes it (§6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    /// This specification, which ships with the plane.
    Grammar,
    /// What the owner of a scope writes for it.
    Charter,
    /// What a group adopts for its own members.
    Conventions,
    /// What a party makes for itself.
    Commitments,
}

/// A norm's modal (§6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Modal {
    /// `must`.
    Must,
    /// `must_not`.
    MustNot,
    /// `may`.
    May,
    /// `can`: a power.
    Can,
}

/// One epoch of a scope's rulebook, which every change to a rule starts (§6.1, law 3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Epoch {
    /// The scope.
    pub scope: Scope,
    /// Its number in the scope.
    pub number: Generation,
}

/// A clause: a rule declared at a layer, with its rollout state, and what it makes an act it
/// matches wait for, where it gates one (§5, §6.1, §6.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Clause {
    /// Its declared name.
    pub name: Name,
    /// The scope it is declared for.
    pub scope: Scope,
    /// Its layer.
    pub layer: Layer,
    /// Its modal.
    pub modal: Modal,
    /// Its rollout state in the scope.
    pub rollout: RolloutState,
    /// What it makes an act it matches wait for, where it gates one (§5, §6.2); none where it
    /// does not.
    pub gate: Option<Gate>,
}

/// What a clause makes an act it matches wait for (§5, §6.1). Closed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Gate {
    /// An approval by any one of the witnesses the clause names, in the order of their names; none
    /// where it names none, and the scope's owner stands in.
    Approval(Vec<Principal>),
}

/// A clause's rollout state: whether it is off, or in `log`, `warn`, `freeze` or `enforce`,
/// for each scope (§6.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RolloutState {
    /// Declared, and does nothing.
    Off,
    /// A breach is recorded for the rule's author, and nothing is stopped.
    Log,
    /// `log`, with the actor also told.
    Warn,
    /// The breaches that exist when it begins are a baseline, and only a new one is refused.
    Freeze,
    /// Enforced.
    Enforce,
}

/// **power**: a norm whose modal is `can` (§12), by its clause.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Power {
    /// The clause.
    pub norm: Name,
}

/// **grant**: a power or a read grade that one party passes on to a named party (§12). It
/// only narrows, and it ends with its source.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Grant {
    /// A power passed on.
    Power {
        /// Who grants it.
        by: Party,
        /// The party named.
        to: Party,
        /// The power.
        power: Power,
        /// Its source.
        source: Id,
    },
    /// A read grade passed on.
    Grade {
        /// Who grants it.
        by: Party,
        /// The party named.
        to: Party,
        /// The grade.
        grade: Grade,
        /// Its source.
        source: Id,
    },
}

/// **objective**: a rule about an outcome over a window, with a measure and a consequence
/// declared in advance (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Objective {
    /// Its declared name.
    pub name: Name,
    /// The measure.
    pub measure: Measure,
    /// The window.
    pub window: Time,
    /// What follows a miss.
    pub consequence: Consequence,
}

/// **consequence**: what a rule declared in advance to follow a missed duty or objective
/// (§6.2). It falls on a scope.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Consequence {
    /// The scope it falls on.
    pub scope: Scope,
    /// The clause that narrows what is admitted there.
    pub clause: Name,
}

/// **witness**: a party whose record of an outcome is authoritative, under a power to
/// witness that kind (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Witness {
    /// The party.
    pub party: Party,
    /// The kind of record it has the power to witness.
    pub kind: Name,
}

/// **judge**: a witness whose record states a belief (§6.4). The plane is never one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Judge(pub Witness);
