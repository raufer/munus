// SPDX-License-Identifier: Apache-2.0
//! The journey `a-task-released-twelve-times`: a sender tells a recipient one thing, and the
//! recipient's runtime takes it and gives it back by `release`, eleven times, taking it again each
//! time: nothing is set aside, and it still waits. The twelfth release meets the line of releases
//! and sets it aside in its own step: its sender is told once, the agent nothing, it has not ended
//! and still waits, and a pull of it is refused `not_held`, since no runtime holds it.

use core::slice;

use crate::driver::{Address, Driver, Refusal};
use crate::invariant::Invariant;
use crate::journey::{Came, Journey, Under, asides, done, held, kept_aside, refused, taken};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "a-task-released-twelve-times",
    says: "A sender tells a recipient one thing; its runtime takes it and releases it eleven times, taking it again each time, and nothing is set aside; the twelfth release sets it aside: its sender is told once, the agent nothing, it has not ended and still waits, and a pull of it is refused `not_held`.",
    holds: &[Invariant::NothingLost, Invariant::EndingsReachTheSender],
    under: &[Under::Nothing],
    restarts: false,
    run,
};

/// What the sender tells.
const TELLS: &str = "the flaky test is back";

/// How many releases set a task aside, by default: the line of releases.
const RELEASES: usize = 12;

/// Runs the journey through `driver`.
fn run(driver: &mut dyn Driver, _: Under) -> Came {
    held(released(driver))
}

/// The task released up to its line and set aside at the last: each `?` ends the run where a step
/// did not come as expected.
fn released(driver: &mut dyn Driver) -> Result<(), Came> {
    let (ana, bo, task, _) = taken(driver, TELLS)?;
    let sender = Address::Agent(ana.clone());
    for _ in 1..RELEASES {
        done("a release before the line", driver.release(&bo, &task))?;
        asides(
            "read the sender before the line",
            driver.asides(&sender, &task),
            0,
        )?;
        done("a take again", driver.take(&bo, &task))?;
    }
    done("the twelfth release", driver.release(&bo, &task))?;
    kept_aside(driver, &ana, &bo, &task)?;
    let not_held = |refusal: &Refusal| refusal.code == "not_held";
    let pulled = driver.pull(&bo, "work", slice::from_ref(&task));
    refused("a pull of it after", pulled, not_held, "`not_held`")
}
