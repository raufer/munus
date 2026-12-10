// SPDX-License-Identifier: Apache-2.0
//! The tests' seam, in place of a host's: each space the machine nudged, in order; the nudges
//! not yet taken by a follower, and whether one is not yet taken by the courier's loop, each
//! listener's own; the next nudges to lose; and the store's clock, which the test moves, so that a
//! listener's wait for the time returns once the clock has reached it.

use std::future::poll_fn;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::Poll;

use kernel::shape::ledger::{Space, Time};
use munus_machine::follow::Nudge;
use store_embedded::Clock;

use crate::space::Hands;

/// What the seam has been given and has given back.
#[derive(Debug, Default)]
struct Rung {
    /// The space of each nudge, in order, lost ones among them.
    named: Vec<Space>,
    /// The spaces nudged and not yet taken by a follower's wait.
    waiting: Vec<Space>,
    /// Whether a space was nudged that the courier's loop has not yet taken.
    any: bool,
    /// How many of the next nudges to lose.
    lose: usize,
    /// How often a follower's wait returned at the time it gave.
    reached: usize,
}

/// The tests' seam over the store's clock.
#[derive(Clone, Debug)]
pub struct Bells {
    /// What it has been given.
    rung: Arc<Mutex<Rung>>,
    /// The store's clock.
    hands: Hands,
}

impl Bells {
    /// A seam over the clock `hands` that has been given nothing.
    pub fn new(hands: Hands) -> Self {
        Self {
            rung: Arc::default(),
            hands,
        }
    }

    /// Loses the next `count` nudges, as a host that misses them would.
    pub fn lose(&self, count: usize) {
        self.rung().lose = count;
    }

    /// The space of each nudge given, in order.
    pub fn named(&self) -> Vec<Space> {
        self.rung().named.clone()
    }

    /// How often a follower's wait returned at the time it gave, not at a nudge.
    pub fn reached(&self) -> usize {
        self.rung().reached
    }

    /// What it has been given, locked.
    fn rung(&self) -> std::sync::MutexGuard<'_, Rung> {
        self.rung.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Nudge for Bells {
    fn nudge(&self, space: &Space) {
        let mut rung = self.rung();
        rung.named.push(space.clone());
        if rung.lose > 0 {
            rung.lose -= 1;
        } else {
            rung.any = true;
            if !rung.waiting.contains(space) {
                rung.waiting.push(space.clone());
            }
        }
    }

    fn nudged(&self, space: &Space, by: Time) -> impl Future<Output = ()> + Send {
        let bells = self.clone();
        let space = space.clone();
        poll_fn(move |_| {
            let mut rung = bells.rung();
            if let Some(at) = rung.waiting.iter().position(|one| *one == space) {
                rung.waiting.remove(at);
                Poll::Ready(())
            } else if bells.hands.now() >= by {
                rung.reached += 1;
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
    }

    fn nudged_any(&self, by: Time) -> impl Future<Output = ()> + Send {
        let bells = self.clone();
        poll_fn(move |_| {
            let mut rung = bells.rung();
            if rung.any {
                rung.any = false;
                Poll::Ready(())
            } else if bells.hands.now() >= by {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
    }
}
