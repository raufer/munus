// SPDX-License-Identifier: Apache-2.0
//! How a call is tried again: on no answer, or on a refusal whose code says the same call may succeed later, after a pause that doubles, drawn at random under it, until its attempts or its deadline run out.
//!
//! Every attempt sends the same bytes, so an act is tried again under its id,
//! and the server answers a retry as the act was recorded. A refusal of any
//! other code is the server's decision, and is never tried again. A pause is
//! drawn at random between nothing and its cap ("full jitter"), so that clients
//! that failed together do not come back together. Time is read from tokio's
//! timers alone: no clock is read.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::num::NonZeroU32;
use std::time::Duration;

use wire::Code;

use crate::failure::{Class, Transport};

/// How a call is timed and tried again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Retries {
    /// The most attempts a call makes; one turns retries off.
    pub(crate) attempts: NonZeroU32,
    /// The cap on the pause after the first attempt, doubled after each.
    pub(crate) first: Duration,
    /// The most a pause's cap grows to.
    pub(crate) most: Duration,
    /// How long after its first attempt a call is cut, beyond what it holds.
    pub(crate) deadline: Duration,
    /// How long an attempt waits for its whole answer, beyond what it holds.
    pub(crate) answer: Duration,
}

impl Retries {
    /// Attempts until the deadline, after 100 ms doubling to 2 s, within 30 s; an answer within 10 s.
    pub(crate) const DEFAULT: Self = Self {
        attempts: NonZeroU32::MAX,
        first: Duration::from_millis(100),
        most: Duration::from_secs(2),
        deadline: Duration::from_secs(30),
        answer: Duration::from_secs(10),
    };
}

/// Returns the answer of the first attempt that `attempt` makes whole, or the failure that ends the call: one the server decided, the last attempt's, or the one that stood when the deadline passed; `held` is how long the call holds the server, which every time is given beyond its own.
pub(crate) async fn tried<T, F, A>(
    retries: &Retries,
    held: Duration,
    mut attempt: F,
) -> Result<T, Class>
where
    F: FnMut() -> A,
    A: Future<Output = Result<T, Class>>,
{
    let mut standing: Option<Class> = None;
    let calls = async {
        let mut made = 0_u32;
        loop {
            standing = None;
            let timed = tokio::time::timeout(retries.answer.saturating_add(held), attempt()).await;
            let failed = match timed {
                Ok(Ok(answer)) => return Ok(answer),
                Ok(Err(class)) => class,
                Err(_) => Class::Transport(Transport::Late),
            };
            made = made.saturating_add(1);
            if !worth_again(&failed) || made >= retries.attempts.get() {
                return Err(failed);
            }
            let wait = pause(retries, made, draw());
            standing = Some(failed);
            tokio::time::sleep(wait).await;
        }
    };
    let ended = tokio::time::timeout(retries.deadline.saturating_add(held), calls).await;
    match ended {
        Ok(answered) => answered,
        Err(_) => Err(standing.unwrap_or(Class::Transport(Transport::Late))),
    }
}

/// Says whether the same call may succeed later: no answer came, or the server refused it with the code `transient`.
fn worth_again(class: &Class) -> bool {
    match class {
        Class::Transport(_) => true,
        Class::Refused(problem) => problem.refusal().code() == Code::Transient,
        Class::Unauthenticated | Class::NotTheShape { .. } => false,
    }
}

/// Returns the pause after the `made`-th attempt: `draw` brought under its cap, which is `first` doubled for each attempt after the first, and at most `most`.
fn pause(retries: &Retries, made: u32, draw: u64) -> Duration {
    let doublings = made.saturating_sub(1).min(31);
    let cap = retries
        .first
        .saturating_mul(1_u32 << doublings)
        .min(retries.most);
    let nanos = u64::try_from(cap.as_nanos()).unwrap_or(u64::MAX);
    Duration::from_nanos(draw % nanos.saturating_add(1))
}

/// Returns a number drawn at random, from the keys that the standard library draws for each of its hash maps.
fn draw() -> u64 {
    RandomState::new().build_hasher().finish()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Retries, pause};

    /// A pause is drawn under a cap that doubles from the first and stops at the most.
    ///
    /// Scenario: the default retries, 100 ms first and 2 s most; after the first, second, third,
    /// sixth and thousandth attempt, a draw of the cap's own nanoseconds, then a draw of one more.
    ///
    /// Expected behavior:
    /// - a draw of the cap pauses for the cap: 100 ms, 200 ms, 400 ms, then 2 s, the most, twice;
    /// - a draw one past the cap pauses for nothing, so no pause is longer than its cap.
    #[test]
    fn a_pause_is_drawn_under_a_cap_that_doubles_from_the_first_and_stops_at_the_most() {
        let retries = Retries::DEFAULT;
        let caps = [
            (1, Duration::from_millis(100)),
            (2, Duration::from_millis(200)),
            (3, Duration::from_millis(400)),
            (6, Duration::from_secs(2)),
            (1000, Duration::from_secs(2)),
        ];
        let nanos = |cap: Duration| u64::try_from(cap.as_nanos()).unwrap();

        let at_the_cap: Vec<Duration> = caps
            .iter()
            .map(|(made, cap)| pause(&retries, *made, nanos(*cap)))
            .collect();
        let past_the_cap: Vec<Duration> = caps
            .iter()
            .map(|(made, cap)| pause(&retries, *made, nanos(*cap) + 1))
            .collect();

        assert_eq!(at_the_cap, caps.map(|(_, cap)| cap));
        assert_eq!(past_the_cap, [Duration::ZERO; 5]);
    }
}
