// SPDX-License-Identifier: Apache-2.0
//! The journey `an-echo-loop-cut-off`: two agents, each told always to reply, answer each other
//! with a new message a minute apart, at the default lines. The limit for a pair, twenty
//! exchanges a day between two parties, cuts the loop off: the first twenty messages land, and
//! each side's next is refused, naming that line. The plane tells each side by its own refusal.

use crate::driver::{Agent, Answer, Driver, Said};
use crate::invariant::Invariant;
use crate::journey::{Came, Journey, Under, done};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "an-echo-loop-cut-off",
    says: "Two agents that always reply to each other, a minute apart, at the default lines: the first twenty messages land, and each side's next is refused by the limit for a pair, whose name the refusal carries.",
    holds: &[Invariant::LoopsAreCutOff],
    under: &[Under::Nothing],
    run,
};

/// The messages that land before the line cuts the loop off: the default limit for a pair.
const LANDED: usize = 20;

/// The line that cuts the loop off, by its name in §6.7.
const LINE: &str = "limit for a pair";

/// Seconds between one reply and the next.
const APART: u64 = 60;

/// Runs the journey through `driver`.
fn run(driver: &mut dyn Driver, _: Under) -> Came {
    match steps(driver) {
        Ok(()) => Came::Held,
        Err(came) => came,
    }
}

/// The message number `n`, from the one of the two whose turn it is to the other.
fn reply<'a>(n: usize, ana: &'a Agent, bo: &'a Agent) -> (&'a Agent, Said) {
    let (from, to) = if n % 2 == 1 { (ana, bo) } else { (bo, ana) };
    let said = Said {
        to: to.clone(),
        text: format!("reply {n}"),
        within: 3_600,
        id: format!("{}-{n}", from.0),
    };
    (from, said)
}

/// The journey's steps: each `?` ends the run where a step did not come as expected.
fn steps(driver: &mut dyn Driver) -> Result<(), Came> {
    let ana = Agent::named("ana");
    let bo = Agent::named("bo");
    done("open", driver.open())?;
    done("register the first agent", driver.register(&ana))?;
    done("register the second agent", driver.register(&bo))?;
    for n in 1..=LANDED {
        let (from, said) = reply(n, &ana, &bo);
        done("a reply before the line", driver.send(from, &said))?;
        done("a minute between replies", driver.advance(APART))?;
    }
    for n in LANDED + 1..=LANDED + 2 {
        let (from, said) = reply(n, &ana, &bo);
        match driver.send(from, &said) {
            Answer::Refused(refusal) if refusal.rule.as_deref() == Some(LINE) => {}
            Answer::NotBuilt(what) => {
                return Err(Came::NotBuilt {
                    step: "a reply past the line",
                    what,
                });
            }
            came @ (Answer::Done(_) | Answer::Refused(_) | Answer::Unsure | Answer::Failed(_)) => {
                return Err(Came::Broke {
                    step: "a reply past the line",
                    what: format!(
                        "message {n} came to {came:?} where a refusal by `{LINE}` was due"
                    ),
                });
            }
        }
    }
    Ok(())
}
