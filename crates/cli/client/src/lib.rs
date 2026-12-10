// SPDX-License-Identifier: Apache-2.0
//! The client of munus: it speaks the wire over HTTP to a munus server, an act, a signal, a read or a wait at a time.
//!
//! A [`Client`] makes four calls, one for each route of the API's version 1,
//! and blocks until each is answered: an act, answered with a [`Receipt`]; a
//! signal, answered with what munus [`Signalled`]; a read, answered with what
//! is [`Seen`]; and a wait, a read that the server holds until what it names
//! has ended or its seconds have passed, answered [`Waited`]. The API's
//! version is its routes' (`/v1/`) alone. Every call states the development
//! token and the principal it is made by, and sends one of the wire's shapes
//! and nothing else: the client holds no rule of the plane, and no word but
//! the wire's.
//!
//! A call with no typed answer fails with one [`Failure`], whose [`Class`]
//! says which: refused, with the problem the server answered; unauthenticated;
//! [`Transport`], where no whole answer came; or an answer that is not the
//! call's shape. An act carries the id its author made before it was first
//! sent, so every attempt sends the same bytes, and an act whose answer leaves
//! it unsure hands back its id and its literal [`Retry`] (§9, clause 3).
//!
//! What an act or a read is made as is the caller's to state, and the
//! session's own seat where it states nothing ([`Client::made_as`]); the wire
//! itself stays explicit.
//!
//! [`Receipt`]: wire::Receipt
//! [`Signalled`]: wire::Signalled
//! [`Seen`]: wire::Seen
//! [`Waited`]: wire::Waited

mod attempt;
mod client;
mod failure;
mod retries;

pub use client::Client;
pub use failure::{Class, Failure, Retry, Transport, Unsendable};
