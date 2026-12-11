// SPDX-License-Identifier: Apache-2.0
//! The journey `a-task-worked-in-many-turns`: a sender tells a recipient one thing, and its runtime
//! takes it. One session pulls it into three turns in a row, each shown it and ended by `attend`
//! with no cursor: each turn finished, so nothing ends and nothing counts towards the line of
//! showings. A fourth turn pulls it and is shown it, as the three before were: a turn that finished
//! counts towards neither line, so a task worked in many turns is never set aside. No one is told
//! it was; it still waits; and the fourth turn's cursor and attend end it, completed by attention,
//! its sender served that ending once.

use core::slice;

use crate::driver::{Address, Completion, Driver, Ending};
use crate::invariant::Invariant;
use crate::journey::{Came, Journey, Under, asides, done, held, served, shown, taken, waiting};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "a-task-worked-in-many-turns",
    says: "A sender tells a recipient one thing, and its runtime takes it; one session pulls it into three turns in a row, each shown it and ended by attend with no cursor, so each finished and nothing ends; a fourth turn is shown it too, since a turn that finished counts towards no line: no one is told it was set aside, it still waits, and the fourth turn's cursor and attend end it, completed by attention, its sender served that ending once.",
    holds: &[
        Invariant::ShownBeforeDone,
        Invariant::NothingLost,
        Invariant::EndingsReachTheSender,
    ],
    under: &[Under::Nothing],
    restarts: false,
    run,
};

/// What the sender tells.
const TELLS: &str = "the tests are slow";

/// The turns that finish before the last, in order.
const FINISHED: [&str; 3] = ["one", "two", "three"];

/// The last turn.
const LAST: &str = "four";

/// Runs the journey through `driver`.
fn run(driver: &mut dyn Driver, _: Under) -> Came {
    held(worked(driver))
}

/// The task shown in three turns that finish, then in a fourth that ends it: each `?` ends the run
/// where a step did not come as expected.
fn worked(driver: &mut dyn Driver) -> Result<(), Came> {
    let (ana, bo, task, showing) = taken(driver, TELLS)?;
    let fetch = slice::from_ref(&task);
    let due = [showing];
    for turn in FINISHED {
        shown("a turn's pull", driver.pull(&bo, turn, fetch), &due)?;
        done("a turn's attend", driver.attend(&bo, turn))?;
        served(
            "read after a turn that finished",
            driver.endings(&ana, &task),
            &[],
        )?;
    }
    shown("the last turn's pull", driver.pull(&bo, LAST, fetch), &due)?;
    let sender = Address::Agent(ana.clone());
    asides(
        "read what the sender was told",
        driver.asides(&sender, &task),
        0,
    )?;
    let agent = Address::Agent(bo.clone());
    asides(
        "read what the agent was told",
        driver.asides(&agent, &task),
        0,
    )?;
    waiting("read what waits at the last turn", driver, &bo, 1)?;
    done("the last turn's cursor", driver.cursor(&bo, &task))?;
    done("the last turn's attend", driver.attend(&bo, LAST))?;
    served(
        "read after the last turn",
        driver.endings(&ana, &task),
        &[Ending::Completed(Completion::Attention)],
    )
}
