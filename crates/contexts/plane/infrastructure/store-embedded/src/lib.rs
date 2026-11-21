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
//! | `beside`, `courier`, `followers`, `operator` | the other groups |
//! | `fault` | what a failure of SQLite answers |
//!
//! What the store has not built answers [`store::Error::NotBuilt`] and writes nothing: the read by
//! region and by due time; a step that rests on a signal, or whose facts carry a region or a due
//! time; a step that names a number past what SQLite's integer holds; and every call of the
//! groups beside the ledger, of the courier, of followers and of the operator.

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
