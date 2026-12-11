// SPDX-License-Identifier: Apache-2.0
//! The clock a server is given: the system's, which no route moves; or one held still, in
//! development, which `POST /v1/clock` moves, and which answers a move only once the courier's loop
//! has passed at the time moved to.
//!
//! The courier's loop reports the store's time each of its calls read and passed at
//! (`machine::courier::Passes::at`); its host tells the held clock each one ([`HeldClock::reported`]).
//! A move to a time answers once a report at that time or later has come ([`HeldClock::passed`]),
//! so a report of a call made before the move, which says an earlier time, never answers it.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::sync::watch;

/// The furthest time the held clock's route moves the clock to, in the store's seconds: the last
/// second of the year 9999, which no clock reads. The store holds times below 2^63, and the plane
/// adds a deadline to the time it reads, a turn's hour or a wait's minutes, so a clock moved near
/// 2^63 would leave every act past what the store holds, with no move back; a move past this is
/// refused before it moves anything.
pub(crate) const FURTHEST: u64 = 253_402_300_799;

/// What the store's clock is, as a server knows it: the system's, or one held still in development.
#[derive(Clone)]
pub enum Clock {
    /// The system's clock: no route moves it, and `/v1/clock` is no route.
    System,
    /// A clock held still, moved by `POST /v1/clock` alone.
    Held(std::sync::Arc<HeldClock>),
}

impl fmt::Debug for Clock {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::System => formatter.write_str("System"),
            Self::Held(held) => write!(formatter, "Held({})", held.now()),
        }
    }
}

/// A clock held still in development: the store reads it, the clock's route moves it forward, and
/// the courier's loop's host tells it the time of each pass reported.
///
/// # Examples
///
/// ```
/// use munus_api_http::HeldClock;
///
/// let held = HeldClock::new(100, || {});
/// assert_eq!(held.now(), 100);
/// assert_eq!(held.moved(160), 160);
/// assert_eq!(held.moved(130), 160);
/// ```
pub struct HeldClock {
    /// The time it holds, in the store's seconds.
    now: AtomicU64,
    /// The latest time a pass of the courier's loop was reported at; none before the first.
    reported: watch::Sender<Option<u64>>,
    /// What nudges every space and the courier's loop, given by the host.
    nudge: Box<dyn Fn() + Send + Sync>,
}

impl HeldClock {
    /// Returns a clock that holds `at`, and nudges through `nudge` each time it is moved.
    #[must_use]
    pub fn new(at: u64, nudge: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            now: AtomicU64::new(at),
            reported: watch::Sender::new(None),
            nudge: Box::new(nudge),
        }
    }

    /// Returns the time it holds, in the store's seconds, which the store reads as its own.
    #[must_use]
    pub fn now(&self) -> u64 {
        self.now.load(Ordering::SeqCst)
    }

    /// Moves it to `to` where `to` is after the time it holds, and nudges; a `to` that is not moves
    /// nothing. Returns the time it holds after, so that a move sent again is answered as the first.
    pub fn moved(&self, to: u64) -> u64 {
        let before = self.now.fetch_max(to, Ordering::SeqCst);
        if to > before {
            (self.nudge)();
        }
        before.max(to)
    }

    /// Notes that the courier's loop reported a call made at `at`, the store's time it read: its
    /// host calls this with each report's `Passes::at`.
    pub fn reported(&self, at: u64) {
        self.reported.send_if_modified(|latest| {
            let later = latest.is_none_or(|latest| at > latest);
            if later {
                *latest = Some(at);
            }
            later
        });
    }

    /// Returns once the courier's loop has reported a call made at `at` or later, at once where one
    /// has; a report of a call made earlier never returns it.
    pub async fn passed(&self, at: u64) {
        let mut reports = self.reported.subscribe();
        let _passed = reports
            .wait_for(|latest| latest.is_some_and(|latest| latest >= at))
            .await;
    }
}

impl fmt::Debug for HeldClock {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HeldClock")
            .field("now", &self.now())
            .field("reported", &*self.reported.borrow())
            .finish_non_exhaustive()
    }
}
