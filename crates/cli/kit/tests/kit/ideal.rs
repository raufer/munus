// SPDX-License-Identifier: Apache-2.0
//! A driver in memory that does what the kit expects of an implementation, or fails in the one way
//! its [`Flaw`] names, so that each branch of a journey is reached with no implementation.

use munus_kit::{Agent, Answer, Driver, Ending, Fault, Said, Sent, Task};

/// The one way the driver fails, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flaw {
    /// It fails in no way.
    None,
    /// It serves each ending twice.
    ServesTwice,
    /// It ends an expired task as completed.
    EndsCompleted,
    /// It answers an ending from the deadline it was told, not from what has ended.
    Remembers,
    /// It accepts a fault and never injects it.
    DropsTheFault,
    /// It cannot make the courier's pass.
    NoCourier,
    /// Its courier ends every open task at any pass, before its deadline too.
    ExpiresEarly,
}

/// One task: its id, its sender, its deadline and its ending, where it has one.
struct Kept {
    task: Task,
    sender: Agent,
    deadline: u64,
    ending: Option<Ending>,
}

/// The driver.
pub struct Ideal {
    flaw: Flaw,
    now: u64,
    agents: Vec<Agent>,
    tasks: Vec<Kept>,
    armed: Option<Fault>,
}

impl Ideal {
    /// A driver that fails as `flaw` names.
    pub const fn with(flaw: Flaw) -> Self {
        Self {
            flaw,
            now: 0,
            agents: Vec::new(),
            tasks: Vec::new(),
            armed: None,
        }
    }

    /// Ends each task whose deadline has passed and that has not ended.
    fn expire(&mut self) {
        let ending = match self.flaw {
            Flaw::EndsCompleted => Ending::Completed,
            Flaw::None
            | Flaw::ServesTwice
            | Flaw::Remembers
            | Flaw::DropsTheFault
            | Flaw::NoCourier
            | Flaw::ExpiresEarly => Ending::Expired,
        };
        for kept in &mut self.tasks {
            let due = kept.deadline < self.now || self.flaw == Flaw::ExpiresEarly;
            if due && kept.ending.is_none() {
                kept.ending = Some(ending);
            }
        }
    }
}

impl Driver for Ideal {
    fn open(&mut self) -> Answer<()> {
        Answer::Done(())
    }

    fn register(&mut self, agent: &Agent) -> Answer<()> {
        self.agents.push(agent.clone());
        Answer::Done(())
    }

    fn send(&mut self, from: &Agent, said: &Said) -> Answer<Sent> {
        if !self.agents.contains(from) || !self.agents.contains(&said.to) {
            return Answer::Failed("an agent that did not register".to_owned());
        }
        let task = Task(format!("task-{}", self.tasks.len() + 1));
        self.tasks.push(Kept {
            task: task.clone(),
            sender: from.clone(),
            deadline: self.now + said.within,
            ending: None,
        });
        Answer::Done(Sent { task })
    }

    fn advance(&mut self, seconds: u64) -> Answer<()> {
        self.now += seconds;
        Answer::Done(())
    }

    fn courier(&mut self) -> Answer<()> {
        if self.flaw == Flaw::NoCourier {
            return Answer::NotBuilt("the courier".to_owned());
        }
        match self.armed.take() {
            None => {
                self.expire();
                Answer::Done(())
            }
            Some(Fault::LoseTheNextAnswer) => {
                self.expire();
                Answer::Unsure
            }
            Some(Fault::FailTheNextCommit) => Answer::Unsure,
        }
    }

    fn endings(&mut self, agent: &Agent, task: &Task) -> Answer<Vec<Ending>> {
        let Some(kept) = self
            .tasks
            .iter()
            .find(|kept| kept.task == *task && kept.sender == *agent)
        else {
            return Answer::Done(Vec::new());
        };
        let ending = match self.flaw {
            Flaw::Remembers => (kept.deadline < self.now).then_some(Ending::Expired),
            Flaw::None
            | Flaw::ServesTwice
            | Flaw::EndsCompleted
            | Flaw::DropsTheFault
            | Flaw::NoCourier
            | Flaw::ExpiresEarly => kept.ending,
        };
        let times = if self.flaw == Flaw::ServesTwice { 2 } else { 1 };
        Answer::Done(ending.map_or_else(Vec::new, |ending| vec![ending; times]))
    }

    fn arm(&mut self, fault: Fault) -> Answer<()> {
        if self.flaw != Flaw::DropsTheFault {
            self.armed = Some(fault);
        }
        Answer::Done(())
    }
}
