// SPDX-License-Identifier: Apache-2.0
//! The journey `expiry-to-an-absent-sender`: a sender sends with a deadline and goes away, no
//! one comes, and when the courier passes after the deadline the task ends `expired`, once, and
//! the sender is served that ending when it comes back, and the task no longer waits. A pass a
//! second before the deadline ends nothing, so that a task that ends early breaks the journey.
//!
//! Under a fault, the fault is armed for the courier's first pass after the deadline. Where the
//! pass's answer is lost, its end has landed, and the next pass adds none; where its write
//! failed, nothing has ended, and the next pass ends the task. Either way the task is open with
//! the plane or ended exactly once at every step the journey reads, and the sender is served the
//! one ending.

use crate::driver::{Agent, Answer, Driver, Ending, Fault, Said};
use crate::invariant::Invariant;
use crate::journey::{ANSWERED_OVER, Came, Journey, Under, done, fell};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "expiry-to-an-absent-sender",
    says: "A sender sends with a deadline and goes away; no one comes; a courier's pass before the deadline ends nothing, and once the courier passes after it, the task has ended expired exactly once, the sender is served that ending, and the task no longer waits.",
    holds: &[Invariant::NothingLost, Invariant::EndingsReachTheSender],
    under: &[
        Under::Nothing,
        Under::Fault(Fault::LoseTheNextAnswer),
        Under::Fault(Fault::FailTheNextCommit),
    ],
    run,
};

/// How long the task may stay open, in seconds.
const WITHIN: u64 = 300;

/// Runs the journey through `driver`, under `under`.
fn run(driver: &mut dyn Driver, under: Under) -> Came {
    match steps(driver, under) {
        Ok(()) => Came::Held,
        Err(came) => came,
    }
}

/// The journey's steps: each `?` ends the run where a step did not come as expected.
fn steps(driver: &mut dyn Driver, under: Under) -> Result<(), Came> {
    let ana = Agent::named("ana");
    let bo = Agent::named("bo");
    done("open", driver.open())?;
    done("register the sender", driver.register(&ana))?;
    done("register the recipient", driver.register(&bo))?;
    let said = Said {
        to: bo,
        text: "status?".to_owned(),
        within: WITHIN,
        id: "ana-1".to_owned(),
    };
    let task = done("send", driver.send(&ana, &said))?.task;
    served("read before the deadline", driver.endings(&ana, &task), &[])?;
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
    let after: &[Ending] = match under {
        Under::Nothing => {
            done("the courier's pass", driver.courier())?;
            &[Ending::Expired]
        }
        Under::Fault(fault) => {
            done("arm the fault", driver.arm(fault))?;
            let pass = driver.courier();
            fell("the courier's pass under the fault", pass, || {
                let endings = done("read after the answered pass", driver.endings(&ana, &task))?;
                Ok(if endings.is_empty() {
                    "the pass was answered and recorded no ending: nothing fell due for the fault to meet".to_owned()
                } else {
                    ANSWERED_OVER.to_owned()
                })
            })?;
            match fault {
                Fault::LoseTheNextAnswer => &[Ending::Expired],
                Fault::FailTheNextCommit => &[],
            }
        }
    };
    served("read after the pass", driver.endings(&ana, &task), after)?;
    done("the courier's next pass", driver.courier())?;
    served(
        "read after the next pass",
        driver.endings(&ana, &task),
        &[Ending::Expired],
    )?;
    let step = "read whether the ended task waits";
    if done(step, driver.waits(&ana, &task))? {
        Err(Came::Broke {
            step,
            what: "the ended task reads as one that waits".to_owned(),
        })
    } else {
        Ok(())
    }
}

/// Holds that the sender was served `due` at `step`.
fn served(step: &'static str, answer: Answer<Vec<Ending>>, due: &[Ending]) -> Result<(), Came> {
    let endings = done(step, answer)?;
    if endings == due {
        Ok(())
    } else {
        Err(Came::Broke {
            step,
            what: format!("the sender was served {endings:?} where {due:?} was due"),
        })
    }
}
