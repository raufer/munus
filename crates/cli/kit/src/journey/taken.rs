// SPDX-License-Identifier: Apache-2.0
//! The journey `taken-never-shown`: a sender sends with a fifteen-minute deadline, and the
//! recipient's runtime takes the task and never pulls it, so no turn shows it. The take moves
//! custody and delivers nothing: the task still waits at the recipient's address, unseen to, and
//! nothing has ended after the take, nor after a courier's pass a second before the deadline. Once
//! the courier passes after the deadline the task has ended expired, the sender is served that
//! ending once, and nothing waits at the recipient.

use crate::driver::{Driver, Ending};
use crate::invariant::Invariant;
use crate::journey::{Came, Journey, Under, done, held, sent, served, up_to_the_deadline, waiting};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "taken-never-shown",
    says: "A sender sends with a fifteen-minute deadline; the recipient's runtime takes the task and never pulls it: the task still waits at the recipient, and nothing has ended after the take or a courier's pass a second before the deadline; once the courier passes after it, the task has ended expired, the sender is served that ending once, and nothing waits.",
    holds: &[Invariant::ShownBeforeDone, Invariant::EndingsReachTheSender],
    under: &[Under::Nothing],
    restarts: false,
    run,
};

/// How long the task may stay open, in seconds: fifteen minutes.
const WITHIN: u64 = 900;

/// Runs the journey through `driver`.
fn run(driver: &mut dyn Driver, _: Under) -> Came {
    held(kept_unshown(driver))
}

/// The task sent, taken, never pulled and expired: each `?` ends the run where a step did not
/// come as expected.
fn kept_unshown(driver: &mut dyn Driver) -> Result<(), Came> {
    let (ana, bo, task) = sent(driver, "please review", WITHIN)?;
    waiting("read the recipient before the take", driver, &bo, 1)?;
    done("take", driver.take(&bo, &task))?;
    waiting("read the recipient after the take", driver, &bo, 1)?;
    served("read after the take", driver.endings(&ana, &task), &[])?;
    up_to_the_deadline(driver, &ana, &task, WITHIN)?;
    done("the courier's pass", driver.courier())?;
    served(
        "read after the pass",
        driver.endings(&ana, &task),
        &[Ending::Expired],
    )?;
    waiting("read the recipient after the pass", driver, &bo, 0)
}
