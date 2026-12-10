// SPDX-License-Identifier: Apache-2.0
//! A driver in memory that does what the kit expects of an implementation, or fails in the one way
//! its [`Flaw`] names, so that each branch of a journey is reached with no implementation. It
//! keeps an act by its author and id, stands the default limit for a pair, twenty, and keeps what
//! it holds across a restart.

use munus_kit::{Agent, Answer, Driver, Ending, Fault, Refusal, Said, Sent, Task};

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
    /// It takes a retry under an id for a new act.
    RetriesAsNew,
    /// It answers an id sent again with other content as a retry.
    NoIdConflict,
    /// It names another line where the limit for a pair refuses.
    MisnamesTheLine,
    /// It stands no limit for a pair.
    NoLine,
    /// It cannot be started again.
    NoRestart,
    /// It forgets, when started again, the ids of the acts it holds.
    ForgetsOnRestart,
    /// Nothing ever falls due: its courier writes nothing.
    NeverDue,
}

/// The limit for a pair at its default.
const PAIR: usize = 20;

/// One task: its id, the act that opened it, its sender and recipient, its deadline and its
/// ending, where it has one.
struct Kept {
    task: Task,
    id: Option<String>,
    text: String,
    sender: Agent,
    to: Agent,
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

    /// Whether `kept` has fallen due: open, and past its deadline.
    fn due(&self, kept: &Kept) -> bool {
        kept.ending.is_none()
            && self.flaw != Flaw::NeverDue
            && (kept.deadline < self.now || self.flaw == Flaw::ExpiresEarly)
    }

    /// Ends each task that has fallen due.
    fn expire(&mut self) {
        let ending = if self.flaw == Flaw::EndsCompleted {
            Ending::Completed
        } else {
            Ending::Expired
        };
        let due: Vec<bool> = self.tasks.iter().map(|kept| self.due(kept)).collect();
        for (kept, due) in self.tasks.iter_mut().zip(due) {
            if due {
                kept.ending = Some(ending);
            }
        }
    }

    /// What a send under an id already held is answered: the act as recorded, or `id_conflict`
    /// where the content differs; none where the id is new, or the flaw takes it for new.
    fn retried(&self, from: &Agent, said: &Said) -> Option<Answer<Sent>> {
        if self.flaw == Flaw::RetriesAsNew {
            return None;
        }
        let kept = self
            .tasks
            .iter()
            .find(|kept| kept.sender == *from && kept.id.as_deref() == Some(said.id.as_str()))?;
        Some(
            if kept.text == said.text || self.flaw == Flaw::NoIdConflict {
                Answer::Done(Sent {
                    task: kept.task.clone(),
                })
            } else {
                Answer::Refused(Refusal {
                    code: "id_conflict".to_owned(),
                    rule: None,
                })
            },
        )
    }

    /// The refusal by the limit for a pair, where the two have exchanged as many as it allows.
    fn past_the_line(&self, from: &Agent, to: &Agent) -> Option<Answer<Sent>> {
        let exchanged = self
            .tasks
            .iter()
            .filter(|kept| {
                (kept.sender == *from && kept.to == *to) || (kept.sender == *to && kept.to == *from)
            })
            .count();
        let rule = if self.flaw == Flaw::MisnamesTheLine {
            "rate"
        } else {
            "limit for a pair"
        };
        (exchanged >= PAIR && self.flaw != Flaw::NoLine).then(|| {
            Answer::Refused(Refusal {
                code: "pair".to_owned(),
                rule: Some(rule.to_owned()),
            })
        })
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
        if let Some(answer) = self.retried(from, said) {
            return answer;
        }
        if let Some(refused) = self.past_the_line(from, &said.to) {
            return refused;
        }
        let armed = self.armed.take();
        if armed == Some(Fault::FailTheNextCommit) {
            return Answer::Unsure;
        }
        let task = Task(format!("task-{}", self.tasks.len() + 1));
        self.tasks.push(Kept {
            task: task.clone(),
            id: Some(said.id.clone()),
            text: said.text.clone(),
            sender: from.clone(),
            to: said.to.clone(),
            deadline: self.now + said.within,
            ending: None,
        });
        if armed == Some(Fault::LoseTheNextAnswer) {
            Answer::Unsure
        } else {
            Answer::Done(Sent { task })
        }
    }

    fn advance(&mut self, seconds: u64) -> Answer<()> {
        self.now += seconds;
        Answer::Done(())
    }

    fn courier(&mut self) -> Answer<()> {
        if self.flaw == Flaw::NoCourier {
            return Answer::NotBuilt("the courier".to_owned());
        }
        if !self.tasks.iter().any(|kept| self.due(kept)) {
            return Answer::Done(());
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
        let ending = if self.flaw == Flaw::Remembers {
            (kept.deadline < self.now).then_some(Ending::Expired)
        } else {
            kept.ending
        };
        let times = if self.flaw == Flaw::ServesTwice { 2 } else { 1 };
        Answer::Done(ending.map_or_else(Vec::new, |ending| vec![ending; times]))
    }

    fn waiting(&mut self, agent: &Agent) -> Answer<usize> {
        Answer::Done(
            self.tasks
                .iter()
                .filter(|kept| kept.to == *agent && kept.ending.is_none())
                .count(),
        )
    }

    fn arm(&mut self, fault: Fault) -> Answer<()> {
        if self.flaw != Flaw::DropsTheFault {
            self.armed = Some(fault);
        }
        Answer::Done(())
    }

    fn restart(&mut self) -> Answer<()> {
        if self.flaw == Flaw::NoRestart {
            return Answer::NotBuilt("a restart".to_owned());
        }
        if self.flaw == Flaw::ForgetsOnRestart {
            for kept in &mut self.tasks {
                kept.id = None;
            }
        }
        Answer::Done(())
    }
}
