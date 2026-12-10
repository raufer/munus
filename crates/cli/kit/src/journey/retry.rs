// SPDX-License-Identifier: Apache-2.0
//! The journeys of a retry under an id: a send whose answer did not come back, made again under
//! the id its client gave it, through the same implementation (`retry-after-a-lost-answer`) and
//! through one started again over the same store (`retry-after-a-restart`).
//!
//! Either way the retry is answered with the one act: one task waits at the recipient, a second
//! retry names the same task, which is the one that waits, and the same id with other content is
//! refused `id_conflict`. Where the write was lost before it landed, nothing waits before the
//! retry, and the retry lands it; where its answer was lost after it landed, the task waits
//! already, and the retry finds it. A client is unsure either way, so only the implementation can
//! answer the read in between. The journey through a restart makes a send that lands before the
//! fault, and reads at its end that it still waits, so that a restart that loses the counts of
//! made ids breaks it whichever write was lost.

use crate::driver::{Agent, Driver, Fault, Said, Task};
use crate::invariant::Invariant;
use crate::journey::{ANSWERED_OVER, Came, Journey, Under, done, fell, refused};

/// The journey through one implementation, which runs with no fault and under each.
pub const AFTER_A_LOST_ANSWER: Journey = Journey {
    word: "retry-after-a-lost-answer",
    says: "A sender's send is answered, or its answer is lost after the write or with it; its client sends again under the same id, and is answered with the one act: one task waits, a second retry names it, and the id with other content is refused.",
    holds: &[Invariant::OneActPerId, Invariant::NothingLost],
    under: &[
        Under::Nothing,
        Under::Fault(Fault::LoseTheNextAnswer),
        Under::Fault(Fault::FailTheNextCommit),
    ],
    run: after_a_lost_answer,
};

/// The journey through an implementation started again between the write and its answer.
pub const AFTER_A_RESTART: Journey = Journey {
    word: "retry-after-a-restart",
    says: "After a send that lands, a sender's send is lost after its write or with it, and what serves the space is ended and started again over the same store; its client sends again under the same id, and is answered with the one act: one task waits, a second retry names it, a send under a new id opens a second task, and the send that landed first still waits.",
    holds: &[Invariant::NothingLost, Invariant::OneActPerId],
    under: &[
        Under::Fault(Fault::LoseTheNextAnswer),
        Under::Fault(Fault::FailTheNextCommit),
    ],
    run: after_a_restart,
};

/// Runs the journey through one implementation.
fn after_a_lost_answer(driver: &mut dyn Driver, under: Under) -> Came {
    match lost_answer(driver, under) {
        Ok(()) => Came::Held,
        Err(came) => came,
    }
}

/// Runs the journey through an implementation started again.
fn after_a_restart(driver: &mut dyn Driver, under: Under) -> Came {
    match restart(driver, under) {
        Ok(()) => Came::Held,
        Err(came) => came,
    }
}

/// The sender, the recipient, and the send its client retries.
fn cast() -> (Agent, Agent, Said) {
    let bo = Agent::named("bo");
    let said = Said {
        to: bo.clone(),
        text: "status?".to_owned(),
        within: 3_600,
        id: "ana-1".to_owned(),
    };
    (Agent::named("ana"), bo, said)
}

/// Opens the space and registers the two agents.
fn opened(driver: &mut dyn Driver, ana: &Agent, bo: &Agent) -> Result<(), Came> {
    done("open", driver.open())?;
    done("register the sender", driver.register(ana))?;
    done("register the recipient", driver.register(bo))
}

/// Makes the first send under `under`: answered with its task where no fault is armed, and none
/// where the armed fault met it; then holds that one task waits at the recipient where the write
/// landed, and none where it failed.
fn first(
    driver: &mut dyn Driver,
    ana: &Agent,
    bo: &Agent,
    said: &Said,
    under: Under,
) -> Result<Option<Task>, Came> {
    let (sent, landed) = match under {
        Under::Nothing => (Some(done("send", driver.send(ana, said))?.task), 1),
        Under::Fault(fault) => {
            done("arm the fault", driver.arm(fault))?;
            let sent = driver.send(ana, said);
            fell(
                "send under the fault",
                sent,
                || Ok(ANSWERED_OVER.to_owned()),
            )?;
            let landed = match fault {
                Fault::LoseTheNextAnswer => 1,
                Fault::FailTheNextCommit => 0,
            };
            (None, landed)
        }
    };
    waiting("read after the send", driver, bo, landed)?;
    Ok(sent)
}

/// Retries the send, and holds that it is answered with the task `first` named, where it named
/// one, that a second retry names the same, and that the task named is one that waits.
fn retried(
    driver: &mut dyn Driver,
    ana: &Agent,
    said: &Said,
    first: Option<Task>,
) -> Result<Task, Came> {
    let task = done("retry", driver.send(ana, said))?.task;
    let again = done("retry again", driver.send(ana, said))?.task;
    match first {
        Some(first) if first != task => Err(Came::Broke {
            step: "retry",
            what: format!("the retry named {task:?} where the send named {first:?}"),
        }),
        Some(_) | None if again != task => Err(Came::Broke {
            step: "retry again",
            what: format!("the second retry named {again:?} where the first named {task:?}"),
        }),
        Some(_) | None => {
            let step = "read the task the retries name";
            if done(step, driver.waits(ana, &task))? {
                Ok(task)
            } else {
                Err(Came::Broke {
                    step,
                    what: format!(
                        "the retries named {task:?}, which does not wait at the recipient"
                    ),
                })
            }
        }
    }
}

/// Holds that `due` tasks wait at `agent`'s address at `step`.
fn waiting(
    step: &'static str,
    driver: &mut dyn Driver,
    agent: &Agent,
    due: usize,
) -> Result<(), Came> {
    let waiting = done(step, driver.waiting(agent))?;
    if waiting == due {
        Ok(())
    } else {
        Err(Came::Broke {
            step,
            what: format!("{waiting} tasks wait at the recipient where {due} was due"),
        })
    }
}

/// Sends a new message under a new id, and holds that it opens a second task at the recipient.
fn second(driver: &mut dyn Driver, ana: &Agent, bo: &Agent, said: Said) -> Result<(), Came> {
    let next = Said {
        text: "and now?".to_owned(),
        id: "ana-2".to_owned(),
        ..said
    };
    done("a send under a new id", driver.send(ana, &next))?;
    waiting("read after a send under a new id", driver, bo, 2)
}

/// The steps through one implementation: each `?` ends the run where a step did not come as
/// expected.
fn lost_answer(driver: &mut dyn Driver, under: Under) -> Result<(), Came> {
    let (ana, bo, said) = cast();
    opened(driver, &ana, &bo)?;
    let sent = first(driver, &ana, &bo, &said, under)?;
    retried(driver, &ana, &said, sent)?;
    waiting("read after the retries", driver, &bo, 1)?;
    let other = Said {
        text: "status, again?".to_owned(),
        ..said.clone()
    };
    refused(
        "the id with other content",
        driver.send(&ana, &other),
        |refusal| refusal.code == "id_conflict",
        "`id_conflict`",
    )?;
    second(driver, &ana, &bo, said)
}

/// The steps through an implementation started again: each `?` ends the run where a step did
/// not come as expected.
fn restart(driver: &mut dyn Driver, under: Under) -> Result<(), Came> {
    let (ana, bo, said) = cast();
    opened(driver, &ana, &bo)?;
    let earlier = Said {
        to: ana.clone(),
        text: "hello".to_owned(),
        within: 3_600,
        id: "bo-1".to_owned(),
    };
    done("an earlier send that lands", driver.send(&bo, &earlier))?;
    let sent = first(driver, &ana, &bo, &said, under)?;
    done("restart", driver.restart())?;
    retried(driver, &ana, &said, sent)?;
    waiting("read after the retries", driver, &bo, 1)?;
    second(driver, &ana, &bo, said)?;
    waiting("read the earlier send's recipient", driver, &ana, 1)
}
