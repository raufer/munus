// SPDX-License-Identifier: Apache-2.0
//! The seam by which the machine nudges what follows its space and the courier's loop, and by
//! which each waits for a nudge or a time: one listener for each space served and one across the
//! spaces, each with its own last look, so that neither takes the other's nudge.
//!
//! A listener is a `Notify`: a nudge given while it does not wait is kept for its next wait, and
//! taking it leaves every other listener's. On the system's clock a listener waits for its time
//! too, in the system's own time, to the second the store reads it; on the held clock time moves
//! only by the clock's route, which nudges every listener, so a listener waits for that alone.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use cli::serve::Clock;
use kernel::shape::ledger::{Space, Time};
use machine::follow::{EVERY, Nudge};
use tokio::sync::Notify;

/// The seam: a listener for each space served, one across them, and the clock they wait by.
#[derive(Clone, Debug)]
pub struct Seam(Arc<Listeners>);

/// What the seam holds.
#[derive(Debug)]
struct Listeners {
    /// The follower of each space served.
    spaces: Vec<(Space, Arc<Notify>)>,
    /// The courier's loop, across the spaces.
    any: Arc<Notify>,
    /// The clock a listener waits by.
    clock: Clock,
}

impl Seam {
    /// Returns the seam of `spaces`, each listener waiting by `clock`.
    pub fn new(spaces: &[Space], clock: Clock) -> Self {
        Self(Arc::new(Listeners {
            spaces: (spaces.iter())
                .map(|space| (space.clone(), Arc::new(Notify::new())))
                .collect(),
            any: Arc::new(Notify::new()),
            clock,
        }))
    }

    /// Nudges every listener: the held clock moved, which may make something due in any space.
    pub fn nudge_every(&self) {
        for (_, follower) in &self.0.spaces {
            follower.notify_one();
        }
        self.0.any.notify_one();
    }

    /// Returns the follower of `space`, none where the seam serves no such space.
    fn follower(&self, space: &Space) -> Option<&Arc<Notify>> {
        (self.0.spaces.iter())
            .find(|(one, _)| one == space)
            .map(|(_, follower)| follower)
    }
}

impl Nudge for Seam {
    fn nudge(&self, space: &Space) {
        if let Some(follower) = self.follower(space) {
            follower.notify_one();
        }
        self.0.any.notify_one();
    }

    fn nudged(&self, space: &Space, by: Time) -> impl Future<Output = ()> + Send {
        nudged_or(self.follower(space).cloned(), self.0.clock, by)
    }

    fn nudged_any(&self, by: Time) -> impl Future<Output = ()> + Send {
        nudged_or(Some(Arc::clone(&self.0.any)), self.0.clock, by)
    }
}

/// Returns once `listener` has been nudged since its last return, or once the store's time on
/// `clock` has reached `by`, whichever comes first.
async fn nudged_or(listener: Option<Arc<Notify>>, clock: Clock, by: Time) {
    let mut nudged = pin!(async {
        match &listener {
            Some(listener) => listener.notified().await,
            None => std::future::pending().await,
        }
    });
    let mut timed = pin!(until(clock, by));
    poll_fn(|context| {
        if nudged.as_mut().poll(context).is_ready() || timed.as_mut().poll(context).is_ready() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
}

/// Returns once the store's time on `clock` has reached `by`: on the system's clock after a sleep
/// to that second, of at most [`EVERY`], since a listener may return sooner and never later; on the
/// held clock never, since a nudge alone tells that it moved.
async fn until(clock: Clock, by: Time) {
    match clock {
        Clock::System => {
            let left = Duration::from_secs(by.0).saturating_sub(super::clock::since_the_epoch());
            tokio::time::sleep(left.min(Duration::from_secs(EVERY.0))).await;
        }
        Clock::Held => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests;
