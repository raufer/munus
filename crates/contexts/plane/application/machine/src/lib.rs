// SPDX-License-Identifier: Apache-2.0
//! The machine: what admits an act and makes a read through a store, deciding nothing, and how
//! it spells what the store holds.
//!
//! The kernel decides; the store keeps; the machine asks the one and writes to the other. A
//! [`Machine`] serves one space, given as a value ([`Setting`]): its owner and the lines of §6.7
//! that stand in it. [`Machine::admit`] converses with the kernel's `Admit` over the store's
//! reads, all at one head, and commits its verdict as one step, or counts its refusal
//! (§8.1); [`Machine::read`] converses with `Project` the same way and commits nothing (§8.3).
//! A question it has not built stops the act as not built, and writes nothing. [`spell`] holds how
//! it spells an entry and a fact as bytes.

mod admit;
mod answer;
mod converse;
mod machine;
mod project;
pub mod spell;

pub use machine::{Admitted, Failed, Machine, Setting, Standing};
