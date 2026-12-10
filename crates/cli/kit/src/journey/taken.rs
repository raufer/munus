// SPDX-License-Identifier: Apache-2.0
//! The journey `taken-never-shown`: a sender sends with a fifteen-minute deadline, and the
//! recipient's runtime takes the task and never pulls it, so no turn shows it. The take moves
//! custody and delivers nothing: the task still waits at the recipient's address, unseen to, and
//! nothing has ended after the take, nor after a courier's pass a second before the deadline. Once
//! the courier passes after the deadline the task has ended expired, the sender is served that
//! ending once, and nothing waits at the recipient.

use crate::driver::{Agent, Driver, Ending, Said};
use crate::invariant::Invariant;
use crate::journey::{Came, Journey, Under, done, served, waiting};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "taken-never-shown",
    says: "A sender sends with a fifteen-minute deadline; the recipient's runtime takes the task and never pulls it: the task still waits at the recipient, and nothing has ended after the take or a courier's pass a second before the deadline; once the courier passes after it, the task has ended expired, the sender is served that ending once, and nothing waits.",
    holds: &[Invariant::ShownBeforeDone, Invariant::EndingsReachTheSender],
    under: &[Under::Nothing],
    run,
};

/// How long the task may stay open, in seconds: fifteen minutes.
const WITHIN: u64 = 900;

/// Runs the journey through `driver`.
fn run(driver: &mut dyn Driver, _: Under) -> Came {
    match steps(driver) {
        Ok(()) => Came::Held,
        Err(came) => came,
    }
}

/// The journey's steps: each `?` ends the run where a step did not come as expected.
fn steps(driver: &mut dyn Driver) -> Result<(), Came> {
    let ana = Agent::named("ana");
    let bo = Agent::named("bo");
    done("open", driver.open())?;
    done("register the sender", driver.register(&ana))?;
    done("register the recipient", driver.register(&bo))?;
    let said = Said {
        to: bo.clone(),
        text: "please review".to_owned(),
        within: WITHIN,
        id: "ana-1".to_owned(),
    };
    let task = done("send", driver.send(&ana, &said))?.task;
    waiting("read the recipient before the take", driver, &bo, 1)?;
    done("take", driver.take(&bo, &task))?;
    waiting("read the recipient after the take", driver, &bo, 1)?;
    served("read after the take", driver.endings(&ana, &task), &[])?;
    done(
        "advance to a second before the deadline",
        driver.advance(WITHIN - 1),
    )?;
    done("the courier's pass before the deadline", driver.courier())?;
    served(
        "read after the pass before the deadline",
        driver.endings(&ana, &task),
        &[],
    )?;
    done("advance past the deadline", driver.advance(2))?;
    done("the courier's pass", driver.courier())?;
    served(
        "read after the pass",
        driver.endings(&ana, &task),
        &[Ending::Expired],
    )?;
    waiting("read the recipient after the pass", driver, &bo, 0)
}
