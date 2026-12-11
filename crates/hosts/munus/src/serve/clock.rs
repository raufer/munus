// SPDX-License-Identifier: Apache-2.0
//! The store's clock, as the program chooses it: the system's, in seconds since the epoch; or,
//! with `--clock held`, the held clock that only `POST /v1/clock` moves.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use api_http::HeldClock;
use kernel::shape::ledger::Time;

/// What the store takes its time from.
#[derive(Clone, Debug)]
pub enum Hands {
    /// The system's clock.
    System,
    /// The held clock, which the clock's route moves.
    Held(Arc<HeldClock>),
}

impl store_embedded::Clock for Hands {
    fn now(&self) -> Time {
        match self {
            Self::System => Time(seconds()),
            Self::Held(held) => Time(held.now()),
        }
    }
}

/// Returns the system's time since the epoch, `0` where the system's clock is set before it.
#[expect(
    clippy::disallowed_methods,
    reason = "the program chooses the clock, and the system's is the store's where none is held"
)]
pub fn since_the_epoch() -> Duration {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
}

/// Returns the system's time in whole seconds since the epoch, as the store keeps time.
pub fn seconds() -> u64 {
    since_the_epoch().as_secs()
}
