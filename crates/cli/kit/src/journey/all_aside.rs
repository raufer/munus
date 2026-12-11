// SPDX-License-Identifier: Apache-2.0
//! The journey `a-pull-whose-tasks-are-all-set-aside`: a sender tells a recipient one thing, and
//! three of the recipient's sessions in a row pull it, are shown it, mark nothing and die, so it
//! meets its line of showings. A fourth session pulls it alone: the answer is empty, the task set
//! aside in that step, and the turn is kept, open, though it fetched nothing. Its sender is told,
//! the agent is not, and the task still waits. The turn's `attend` is done, since the turn is open,
//! and ends nothing: nothing is shown in it. A pull into the turn after it is refused
//! `turn_ended`, as for any turn its runtime ended.

use core::slice;

use crate::driver::{Address, Driver, Refusal};
use crate::invariant::Invariant;
use crate::journey::{Came, Journey, Under, asides, done, held, refused, served, shown, taken};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "a-pull-whose-tasks-are-all-set-aside",
    says: "A sender tells a recipient one thing; three of its sessions in a row are shown it and die; a fourth pulls it alone and is answered with nothing, the task set aside in that step and the turn kept open: the sender is told, the agent not, and the task still waits; the turn's attend is done and ends nothing, and a pull into it after is refused `turn_ended`.",
    holds: &[Invariant::ShownBeforeDone, Invariant::NothingLost],
    under: &[Under::Nothing],
    restarts: false,
    run,
};

/// What the sender tells.
const TELLS: &str = "the queue is backing up";

/// The name each session gives its turn.
const TURN: &str = "work";

/// How many sessions in a row are shown it and die before it meets its line.
const SESSIONS: usize = 3;

/// Runs the journey through `driver`.
fn run(driver: &mut dyn Driver, _: Under) -> Came {
    held(all_aside(driver))
}

/// The one task set aside at a pull that names it alone, and the turn kept and ended with nothing:
/// each `?` ends the run where a step did not come as expected.
fn all_aside(driver: &mut dyn Driver) -> Result<(), Came> {
    let (ana, bo, task, showing) = taken(driver, TELLS)?;
    let fetch = slice::from_ref(&task);
    let due = [showing];
    for _ in 0..SESSIONS {
        shown(
            "a session's pull before the line",
            driver.pull(&bo, TURN, fetch),
            &due,
        )?;
        done("a new session's start", driver.register(&bo))?;
    }
    shown(
        "the fourth session's pull",
        driver.pull(&bo, TURN, fetch),
        &[],
    )?;
    let sender = Address::Agent(ana.clone());
    asides(
        "read what the sender was told",
        driver.asides(&sender, &task),
        1,
    )?;
    let agent = Address::Agent(bo.clone());
    asides(
        "read what the agent was told",
        driver.asides(&agent, &task),
        0,
    )?;
    done("the fourth session's attend", driver.attend(&bo, TURN))?;
    served("read after the attend", driver.endings(&ana, &task), &[])?;
    let step = "read whether the task waits";
    if !done(step, driver.waits(&ana, &task))? {
        return Err(Came::Broke {
            step,
            what: "the task set aside no longer waits".to_owned(),
        });
    }
    let ended = |refusal: &Refusal| refusal.code == "turn_ended";
    let pulled = driver.pull(&bo, TURN, fetch);
    refused(
        "a pull into the attended turn",
        pulled,
        ended,
        "`turn_ended`",
    )
}
