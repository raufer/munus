// SPDX-License-Identifier: Apache-2.0
//! The HTTP API of munus: the routes of its version 1 over a machine, who calls, the problem form
//! and the bounds. A driving adapter: it adapts HTTP to the machine's calls, and decides nothing.
//!
//! A [`Server`] is one value, made of what its host gives it: a listener on `127.0.0.1`, a machine
//! that speaks the wire ([`machine::Speak`]), the [`Token`] a call is let in by, the [`Mode`] every
//! answer states in `munus-mode`, and the [`Clock`] the store reads. It serves, each `POST`:
//!
//! - `/v1/spaces/{space}/acts`: a `wire::Act`, answered with its `wire::Receipt`;
//! - `/v1/spaces/{space}/signals`: a `wire::Signal`, answered with what munus kept, a
//!   `wire::Signalled`;
//! - `/v1/spaces/{space}/reads`: a `wire::Read`, answered with what is `wire::Seen`, nothing there
//!   among it, `{"nothing":{}}`, for what does not exist and for what its reader may not see alike;
//! - `/v1/spaces/{space}/waits?seconds=<n>`: a `wire::Read` held until what it names has ended or
//!   its seconds have passed, 60 where it gives none, 0 answered at once, past 300 `malformed`,
//!   answered `wire::Waited`; a caller that leaves lets its wait go, and so does a stop;
//! - `/v1/clock`, where the clock is held ([`HeldClock`]): a `wire::Advance`, answered
//!   `wire::Advanced` once the courier's loop has passed at the time the clock holds;
//!
//! and `GET /livez` and `GET /readyz`, which answer an empty 200 without a token.
//!
//! A call names `127.0.0.1` or `localhost` as its host, with any port, or is refused
//! `foreign_host`, 421; then every call but health carries `authorization: Bearer <token>`, or is
//! refused `unauthenticated`, 401, the one answer whatever it asked; then its route, its method,
//! its principal, stated in `munus-principal` and believed in development alone, and its space,
//! but for the held clock's, which is no one's act; then its body, read within the [`Bounds`]. A
//! call answered before its body is read has its body read off first, to twice the bound, so that
//! its caller reads the answer and not a reset. Waits hold at most `Bounds::waits` of the
//! connections, so that the rest stay for the calls answered at once; a wait past that share is
//! refused `busy`, 503, with `Retry-After`.
//!
//! Every answer of 400 to 599 carries the wire's `Problem`, whose status is its line's: a plane's
//! refusal is 409, `not_built` 501, `unavailable` and `busy` 503, the one status of the code
//! `transient`, and a fault `internal_error`, 500. A head that hyper cannot read is answered by
//! hyper's own status line, 400, 431 or 414, before any route; a body that does not come whole in
//! its time is cut off with no answer.

mod answer;
mod body;
mod bounds;
mod call;
mod caller;
mod clock;
mod refused;
mod route;
mod server;
mod wait;

pub use answer::Mode;
pub use bounds::Bounds;
pub use caller::Token;
pub use clock::{Clock, HeldClock};
pub use server::{Server, Unserved};
