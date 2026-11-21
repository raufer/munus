// SPDX-License-Identifier: Apache-2.0
//! The storage suite: a function for each clause of what a store must give, which each store's tests run, and the wrapper that injects faults at the port's edge.
//!
//! A store is admitted by the suite (`docs/store.md`). Each clause is an `async fn` that takes
//! a [`Factory`]: the store's tests hand the suite new places to keep a store in, handles opened
//! on them, and their own way to run work at once. The suite starts no thread and drives no
//! future: the store's tests drive each clause with whatever drives the store.
//!
//! Each group of the port that the suite holds is a module, with its clauses, its closed sum
//! (such as [`ledger::Clause`]), one function that runs a clause by its member, and one that
//! runs every clause of the group into a [`Run`]:
//!
//! | Module | The group it holds | Its clauses |
//! |---|---|---|
//! | [`ledger`] | a step: the reads by id, by party and by overlap of regions, the store's time and the one commit | the unit, the order, the whole step, the era, the id, writers and readers at once, what is kept |
//! | [`beside`] | what takes no revision | a signal's last value, a refusal's count, the last time the plane could admit, the commit that rests on a signal |
//! | [`courier`] | the courier, and the read by due time | the time asked and not the store's clock, the earliest first across spaces and the limit, what steps move, a signal's due time, the read by due time |
//!
//! A clause never panics. It answers [`Ran::Held`], [`Ran::Lacked`] where the store lacks the
//! [`store::Capability`] it needs, or a [`Broken`] that says what the store answered against
//! what was due. So one assertion over a [`Run`] shows every clause that broke and every clause
//! that was not run.
//!
//! [`Faults`] wraps a store and injects a fault at one of two points of the commit, a
//! [`Point`]: before it, or after it and before its answer. Every other call passes through.
//!
//! What the suite does not hold yet: what a step adds to a measure and the seats whose head it
//! advances, which a step writes and no call of the port reads back; content read back byte
//! for byte, and the order of a whole ledger, which only the feed reads; overlap of a prefix or
//! an interval of seats; that an entry's time is not after the store's own; a step of an era
//! before the store's on a store whose era has not moved, which needs a restore or an import;
//! durability, an acknowledged step surviving the end of its process, which the harness that
//! ends a process holds; and how a signal's due time and a fact's combine for one thing, which
//! is not settled.

pub mod beside;
mod calls;
pub mod courier;
mod factory;
mod faults;
mod fixture;
mod judge;
pub mod ledger;
mod ran;

pub use factory::Factory;
pub use faults::{Faults, Point};
pub use ran::{Broken, Ran, Run};
