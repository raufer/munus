// SPDX-License-Identifier: Apache-2.0
//! The suite's own tests, with no store: every clause fails against a store that has built
//! nothing, a store that lacks a capability is not run on the clauses that need it, the wrapper
//! faults a commit or a pull's keep at its two points and passes every other call, and a run says what held, what was not
//! run and what broke. That a clause holds on a right store is shown by each store's own tests;
//! the anchor's clauses hold here on the anchor in memory, which the port ships.

#[cfg(test)]
mod anchor;
#[cfg(test)]
mod carried;
#[cfg(test)]
mod counted;
#[cfg(test)]
mod faults;
#[cfg(test)]
mod kills;
#[cfg(test)]
mod proof;
#[cfg(test)]
mod run;
#[cfg(test)]
mod second;
#[cfg(test)]
mod turns;
#[cfg(test)]
mod unbuilt;

/// Polls a future once and returns what it gave; every future of these tests answers at once.
#[cfg(test)]
fn ready<F: Future>(future: F) -> F::Output {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the future did not answer at once"),
    }
}
