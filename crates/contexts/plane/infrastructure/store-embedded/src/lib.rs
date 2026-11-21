// SPDX-License-Identifier: Apache-2.0
//! The embedded store: the store's port kept in SQLite, the one crate that reaches it.
//!
//! A store is kept at a place, and served through handles opened on it, each a connection of
//! its own. [`Memory`] is a place in memory: one named database of SQLite's `memdb`, which a
//! connection held for the store's life keeps. [`Embedded`] is a handle, and implements every
//! group of the port. The store's time is the [`Clock`] it is given, held never to run back.
//!
//! Every call runs its statements at its first poll, on the thread that polls it, and answers
//! then: SQLite's binding is synchronous, and the port is not bent to it. Nothing is boxed and no
//! runtime is named, so a host calls the store where blocking is allowed.
//!
//! | Module | What it holds |
//! |---|---|
//! | `memory` | the place in memory, its connections and the store's time |
//! | `schema` | the migrations, and the schema's version |
//! | `keys` | the form each key of the kernel is kept in |
//! | `ledger` | the group of a step: the reads and the store's time |
//! | `commit` | the one write |
//! | `beside` | what takes no revision: a signal's last value, a refusal's count, the last time the plane could admit |
//! | `courier`, `followers`, `operator` | the other groups |
//! | `fault` | what a failure of SQLite answers |
//!
//! A number of the kernel is kept as SQLite's integer, so a call that names a generation, a
//! revision, a time or an era not below 2^63 is refused whole with [`store::Error::TooLarge`].
//! What the store has not built answers [`store::Error::NotBuilt`] and writes nothing: the read by
//! due time; the read by a prefix or an interval of seats, and a step whose facts cover one; and
//! every call of the courier, of followers and of the operator.

mod beside;
mod commit;
mod courier;
mod fault;
mod followers;
mod keys;
mod ledger;
mod memory;
mod operator;
mod schema;

pub use memory::{Clock, Embedded, Memory};
