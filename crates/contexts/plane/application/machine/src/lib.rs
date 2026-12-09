// SPDX-License-Identifier: Apache-2.0
//! The machine admits an act and makes a read through a store, deciding nothing.
//!
//! The kernel decides; the store keeps; the machine asks the one and writes to the other. A
//! [`Machine`] serves one space, given as a value ([`Setting`]): its owner and the lines of §6.7
//! that stand in it. [`Machine::admit`] converses with the kernel's `Admit` over the store's
//! reads, all at one head, and commits its verdict as one step, or counts its refusal
//! (§8.1); [`Machine::react`] converses with `React` the same way, as the courier, and commits
//! what it records (§8.2); [`courier::pass`] is the courier's loop, one pass over each space the
//! store's due list names, read on past each space it passed; [`Machine::read`] converses with `Project` and commits nothing (§8.3).
//! A question it has not built stops the act as not built, and writes nothing. [`spell`] holds how
//! it spells what the store holds, an entry and a fact, as bytes.

mod admit;
mod answer;
mod converse;
pub mod courier;
mod machine;
mod project;
mod react;
pub mod spell;

pub use machine::{Admission, Failed, Machine, Pass, Setting, Standing};
