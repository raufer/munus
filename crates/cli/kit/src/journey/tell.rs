// SPDX-License-Identifier: Apache-2.0
//! The journey `a-tell-attended`: a sender tells a recipient something that asks for nothing.
//! The recipient's runtime takes it and pulls it into a first turn, which it attends with no
//! cursor shown through it: its agent was never shown it, so nothing ends, and the turn, ended,
//! takes no more pulls. Its next turn pulls it, the runtime reports the cursor shown through it,
//! which ends nothing by itself, and attends: the task ends completed by attention, with nothing
//! said back, and the sender is served that ending once.

use crate::driver::{Agent, Completion, Driver, Ending, Said};
use crate::invariant::Invariant;
use crate::journey::{Came, Journey, Under, done, refused, served, shown};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "a-tell-attended",
    says: "A sender tells a recipient something that asks for nothing; the recipient's runtime takes it and pulls it into a turn that shows it to no one and is attended: nothing ends, and the ended turn takes no more pulls; its next turn pulls it, reports the cursor shown through it and is attended: the task ends completed by attention, nothing said back, and the sender is served that ending once.",
    holds: &[
        Invariant::TellsAreFree,
        Invariant::ShownBeforeDone,
        Invariant::EndingsReachTheSender,
    ],
    under: &[Under::Nothing],
    run,
};

/// The turn that shows the task to no one.
const FIRST: &str = "first";

/// The turn that shows it.
const SECOND: &str = "second";

/// The code that refuses a pull into a turn that has ended, as §8.1 lists it.
const ENDED: &str = "turn_ended";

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
        text: "the build is green".to_owned(),
        within: 3_600,
        id: "ana-1".to_owned(),
    };
    let task = done("send", driver.send(&ana, &said))?.task;
    let fetch = core::slice::from_ref(&task);
    done("take", driver.take(&bo, &task))?;
    shown(
        "pull into the first turn",
        driver.pull(&bo, FIRST, fetch),
        &task,
    )?;
    done("attend the first turn", driver.attend(&bo, FIRST))?;
    served(
        "read after a turn that showed it to no one",
        driver.endings(&ana, &task),
        &[],
    )?;
    refused(
        "pull into the ended turn",
        driver.pull(&bo, FIRST, fetch),
        |refusal| refusal.code == ENDED,
        "`turn_ended`",
    )?;
    shown(
        "pull into the second turn",
        driver.pull(&bo, SECOND, fetch),
        &task,
    )?;
    done("the cursor", driver.cursor(&bo, &task))?;
    served("read after the cursor", driver.endings(&ana, &task), &[])?;
    done("attend the second turn", driver.attend(&bo, SECOND))?;
    served(
        "read after the attend",
        driver.endings(&ana, &task),
        &[Ending::Completed(Completion::Attention)],
    )
}
