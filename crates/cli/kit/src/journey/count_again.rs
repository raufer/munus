// SPDX-License-Identifier: Apache-2.0
//! The journey `a-finished-turn-starts-the-count-again`: the line of showings counts turns that
//! ended unfinished in a row. A sender tells a recipient one thing, and its runtime takes it. Two
//! of the recipient's sessions in a row are shown it and die; a third is shown it in a turn it ends
//! by `attend`, with no cursor, so that turn finished and nothing ends; the third then pulls it into
//! another turn and dies, and so does a fourth. Four turns showed it and ended unfinished, but not
//! three in a row since the one that finished, so a fifth session's pull still shows it, no one is
//! told it was set aside, and that session's cursor and attend end it, completed by attention.

use core::slice;

use crate::driver::{Address, Completion, Driver, Ending};
use crate::invariant::Invariant;
use crate::journey::{Came, Journey, Under, asides, done, held, served, shown, taken};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "a-finished-turn-starts-the-count-again",
    says: "A sender tells a recipient one thing, and its runtime takes it; two sessions in a row are shown it and die; a third is shown it in a turn it attends, which finished, then in another, and dies; a fourth is shown it and dies; four turns ended unfinished, but not three in a row since the one that finished, so a fifth session is shown it still: no one is told it was set aside, and the fifth's cursor and attend end it, completed by attention.",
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
const TELLS: &str = "the cache is stale";

/// The name each session gives the turn it dies in.
const TURN: &str = "work";

/// The turn the third session attends.
const ATTENDED: &str = "attended";

/// Runs the journey through `driver`.
fn run(driver: &mut dyn Driver, _: Under) -> Came {
    held(count_again(driver))
}

/// The count of showings started again by a turn that finished: each `?` ends the run where a step
/// did not come as expected.
fn count_again(driver: &mut dyn Driver) -> Result<(), Came> {
    let (ana, bo, task, showing) = taken(driver, TELLS)?;
    let fetch = slice::from_ref(&task);
    let due = [showing];
    for _ in 0..2 {
        shown(
            "a pull before the turn that finished",
            driver.pull(&bo, TURN, fetch),
            &due,
        )?;
        done("a new session's start", driver.register(&bo))?;
    }
    shown(
        "the attended turn's pull",
        driver.pull(&bo, ATTENDED, fetch),
        &due,
    )?;
    done("the attended turn's attend", driver.attend(&bo, ATTENDED))?;
    served(
        "read after the turn that finished",
        driver.endings(&ana, &task),
        &[],
    )?;
    for _ in 0..2 {
        shown(
            "a pull after the turn that finished",
            driver.pull(&bo, TURN, fetch),
            &due,
        )?;
        done("a new session's start", driver.register(&bo))?;
    }
    shown(
        "the fifth session's pull",
        driver.pull(&bo, TURN, fetch),
        &due,
    )?;
    let sender = Address::Agent(ana.clone());
    asides(
        "read what the sender was told",
        driver.asides(&sender, &task),
        0,
    )?;
    done("the fifth session's cursor", driver.cursor(&bo, &task))?;
    done("the fifth session's attend", driver.attend(&bo, TURN))?;
    served(
        "read after the fifth session's attend",
        driver.endings(&ana, &task),
        &[Ending::Completed(Completion::Attention)],
    )
}
