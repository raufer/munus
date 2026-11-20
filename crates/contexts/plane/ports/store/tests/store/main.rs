// SPDX-License-Identifier: Apache-2.0
//! The port's tests, with no adapter: the anchor in memory, each group handed alone, the codes
//! of the error, and the capabilities a store may lack. Every clause a backend must meet is the
//! storage suite's.

use std::pin::pin;
use std::task::{Context, Poll, Waker};

#[cfg(test)]
mod anchor;
#[cfg(test)]
mod capability;
#[cfg(test)]
mod errors;
#[cfg(test)]
mod groups;

/// Polls a future once and returns what it gave; every future of these tests answers at once.
#[cfg(test)]
fn ready<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    match future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("the future did not answer at once"),
    }
}
