// SPDX-License-Identifier: Apache-2.0
//! The journey `two-tasks-set-aside-in-one-pull`: two senders each tell a recipient one thing.
//! Three of the recipient's sessions in a row pull both, are shown both, mark nothing and die, so
//! each thing meets its line of showings. The first sender tells a third thing, and a fourth
//! session takes it and pulls all three: it is shown the third alone, and both of the first two
//! are set aside in that one step, each told to its own sender alone, and the agent told nothing;
//! both still wait. The runtime's next pull names all three and is refused `not_held`; made again
//! a task at a time, it gives up the first two and is shown the third, and its cursor and attend
//! end the third, completed by attention.
//!
//! Each sender is read for both things set aside, so a pull that set aside one of two tasks at the
//! line, or told one sender of the other's task, is caught.

use core::slice;

use crate::driver::{Address, Agent, Completion, Driver, Ending, Refusal, Said, Shown, Task};
use crate::invariant::Invariant;
use crate::journey::{Came, Journey, Under, asides, done, held, opened, refused, served, shown};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "two-tasks-set-aside-in-one-pull",
    says: "Two senders each tell a recipient one thing; three of its sessions in a row are shown both and die; the first sender tells a third thing, and a fourth session pulls all three: it is shown the third alone, and both of the first two are set aside in that one pull, each told to its own sender alone and to the agent never, and both still wait. Made again a task at a time, the next pull gives the first two up and shows the third, which the cursor and the attend end, completed by attention.",
    holds: &[
        Invariant::ShownBeforeDone,
        Invariant::NothingLost,
        Invariant::EndingsReachTheSender,
    ],
    under: &[Under::Nothing],
    restarts: false,
    run,
};

/// How long each task may stay open, in seconds: an hour, which the journey's clock never reaches.
const WITHIN: u64 = 3_600;

/// The name each session gives its turn.
const TURN: &str = "work";

/// How many sessions in a row are shown a thing and die before it meets its line.
const SESSIONS: usize = 3;

/// Runs the journey through `driver`.
fn run(driver: &mut dyn Driver, _: Under) -> Came {
    held(set_aside_two(driver))
}

/// Has `from` tell `to` `text` under `id`, and `to`'s runtime take it; returns it as a turn that
/// shows it must.
fn told(
    driver: &mut dyn Driver,
    (from, to): (&Agent, &Agent),
    text: &str,
    id: &str,
) -> Result<Shown, Came> {
    let said = Said {
        to: to.clone(),
        text: text.to_owned(),
        within: WITHIN,
        id: id.to_owned(),
    };
    let task = done("send", driver.send(from, &said))?.task;
    done("take", driver.take(to, &task))?;
    Ok(Shown::saying(&task, text))
}

/// The tasks of `shown`, in order.
fn tasks(shown: &[Shown]) -> Vec<Task> {
    shown.iter().map(|shown| shown.task.clone()).collect()
}

/// The two set aside at one pull and the third seen to: each `?` ends the run where a step did not
/// come as expected.
fn set_aside_two(driver: &mut dyn Driver) -> Result<(), Came> {
    let (ana, cara, bo) = (
        Agent::named("ana"),
        Agent::named("cara"),
        Agent::named("bo"),
    );
    opened(driver, &ana, &bo)?;
    done("register the second sender", driver.register(&cara))?;
    let first = told(driver, (&ana, &bo), "the deploy is stuck", "ana-1")?;
    let second = told(driver, (&cara, &bo), "the disk is full", "cara-1")?;
    let both = [first.clone(), second.clone()];
    for _ in 0..SESSIONS {
        let pulled = driver.pull(&bo, TURN, &tasks(&both));
        shown("a session's pull before the line", pulled, &both)?;
        done("a new session's start", driver.register(&bo))?;
    }
    let third = told(driver, (&ana, &bo), "the review is in", "ana-2")?;
    let all = [first.clone(), second.clone(), third.clone()];
    let rest = slice::from_ref(&third);
    let pulled = driver.pull(&bo, TURN, &tasks(&all));
    shown("the fourth session's pull", pulled, rest)?;
    let not_held = |refusal: &Refusal| refusal.code == "not_held";
    let pulled = driver.pull(&bo, TURN, &tasks(&all));
    refused(
        "the next pull, naming all three",
        pulled,
        not_held,
        "`not_held`",
    )?;
    for gone in &both {
        let pulled = driver.pull(&bo, TURN, slice::from_ref(&gone.task));
        refused("a pull of one set aside", pulled, not_held, "`not_held`")?;
    }
    let pulled = driver.pull(&bo, TURN, slice::from_ref(&third.task));
    shown("the third pulled alone", pulled, rest)?;
    done("the cursor", driver.cursor(&bo, &third.task))?;
    done("the attend", driver.attend(&bo, TURN))?;
    let attention = [Ending::Completed(Completion::Attention)];
    served(
        "read the third's endings",
        driver.endings(&ana, &third.task),
        &attention,
    )?;
    told_each((&ana, &cara, &bo), (&first.task, &second.task), driver)
}

/// Holds what each was told of the two set aside: each sender was told once of its own and never of
/// the other's, the agent never, and neither has ended or stopped waiting.
fn told_each(
    (ana, cara, bo): (&Agent, &Agent, &Agent),
    (first, second): (&Task, &Task),
    driver: &mut dyn Driver,
) -> Result<(), Came> {
    let (ana_at, cara_at) = (Address::Agent(ana.clone()), Address::Agent(cara.clone()));
    let bo_at = Address::Agent(bo.clone());
    asides(
        "read what the first sender was told of the first",
        driver.asides(&ana_at, first),
        1,
    )?;
    asides(
        "read what the first sender was told of the second",
        driver.asides(&ana_at, second),
        0,
    )?;
    asides(
        "read what the second sender was told of the second",
        driver.asides(&cara_at, second),
        1,
    )?;
    asides(
        "read what the second sender was told of the first",
        driver.asides(&cara_at, first),
        0,
    )?;
    asides(
        "read what the agent was told of the first",
        driver.asides(&bo_at, first),
        0,
    )?;
    asides(
        "read what the agent was told of the second",
        driver.asides(&bo_at, second),
        0,
    )?;
    served("read the first's endings", driver.endings(ana, first), &[])?;
    served(
        "read the second's endings",
        driver.endings(cara, second),
        &[],
    )?;
    for (step, sender, task) in [
        ("read whether the first waits", ana, first),
        ("read whether the second waits", cara, second),
    ] {
        if !done(step, driver.waits(sender, task))? {
            return Err(Came::Broke {
                step,
                what: "a task set aside no longer waits".to_owned(),
            });
        }
    }
    Ok(())
}
