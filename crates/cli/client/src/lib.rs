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
//! [`Transport`], where no whole answer came; an answer that is not the call's
//! shape; or [`Withheld`], where the client sent nothing.
//!
//! What an act or a read is made as is the caller's to state, and the
//! session's own seat where it states nothing ([`Client::made_as`]); the wire
//! itself stays explicit.
//!
//! # Whether an act was recorded
//!
//! An act carries the id its author made before it was first sent, so every
//! attempt sends the same bytes. Its call ends sure, where an answer says
//! whether the act was recorded, or unsure, where none does, and then hands
//! back the act's literal [`Retry`] (§9, clause 3). The verdict is over every
//! attempt, not the last alone: once one may have landed, only an answer about
//! the act's own id makes it sure, since the refusal of one attempt says
//! nothing of another.
//!
//! | What ended the call | An attempt before it may have landed | None before it may have |
//! |---|---|---|
//! | 200 with the act's receipt, which names its id and its digest | sure: recorded | sure: recorded |
//! | a problem of 400 to 499 whose reason is `id_conflict` | sure: not recorded, as another act holds its id | sure: not recorded |
//! | 401 | unsure | sure: not recorded |
//! | any other problem of 400 to 499, or of 501, a stop as not built | unsure | sure: not recorded |
//! | a problem of 500 to 599 but 501, or of any status with the code `transient` | unsure | unsure: it may have landed |
//! | an answer that is not the shape: another status, a body that is neither a receipt nor a problem, a problem that says another status than the answer's, or a receipt of another id or digest | unsure | unsure: it may have landed |
//! | no whole answer: the connection dropped, or the answer was late | unsure | unsure: it may have landed |
//! | no connection, or no request that could be sent | unsure | unsure, as no answer came, though nothing landed |
//! | a retry withheld from another server or principal | unsure, as it was | never read so |
//!
//! A retry may have been sent before, by this process or by another that read
//! it, so the first column is always [`Client::again`]'s.
//!
//! [`Receipt`]: wire::Receipt
//! [`Signalled`]: wire::Signalled
//! [`Seen`]: wire::Seen
//! [`Waited`]: wire::Waited

mod attempt;
mod client;
mod failure;
mod retries;
mod retry;
mod verdict;

pub use client::Client;
pub use failure::{Class, Failure, Transport, Unsendable, Withheld};
pub use retry::Retry;
