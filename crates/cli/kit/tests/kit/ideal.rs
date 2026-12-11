// SPDX-License-Identifier: Apache-2.0
//! A driver in memory that does what the kit expects of an implementation, or fails in the one way
//! its [`Flaw`] names, so that each branch of a journey is reached with no implementation. It
//! keeps an act by its author and id, stands the default limit for a pair, twenty, and keeps what
//! it holds across a restart. Each answer it gives a journey is read from what it holds, but where
//! a flaw says it answers from what it told a journey before. The showing, a take, a pull into a
//! turn, a cursor, an attend and an answer, is in `ideal/showing.rs`.

mod showing;

use munus_kit::journey::{Came, JOURNEYS, Journey};
use munus_kit::{
    Address, Agent, Answer, Completion, Driver, Ending, Fault, Refusal, Said, Sent, Shown, Task,
};

use showing::Turned;

/// The journey named `word`.
pub fn journey(word: &str) -> &'static Journey {
    JOURNEYS
        .iter()
        .find(|journey| journey.word == word)
        .unwrap()
}

/// What each run of `journey`, under each thing it runs under, came to through the driver that
/// fails as `flaw` names: the kind, and the step where it did not hold.
pub fn ran(journey: &Journey, flaw: Flaw) -> Vec<(&'static str, &'static str)> {
    journey
        .under
        .iter()
        .map(
            |under| match (journey.run)(&mut Ideal::with(flaw), *under) {
                Came::Held => ("held", ""),
                Came::Broke { step, .. } => ("broke", step),
                Came::NotBuilt { step, .. } => ("not built", step),
            },
        )
        .collect()
}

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
    /// It answers how many tasks wait from the sends it answered, not from what it holds.
    WaitingFromMemory,
    /// It answers a send under an id it answered before from that answer, whatever it holds.
    RetryFromMemory,
    /// Its limit for a pair refuses only the agent registered first.
    OneSideOnly,
    /// It answers a retry with the act as recorded, and also opens a second task.
    HiddenSecondTask,
    /// It starts its count of made task ids again from nothing when it is started again.
    ResetsCountsOnRestart,
    /// It refuses an id sent again with other content as a repeat, not `id_conflict`.
    RefusesAsRepeat,
    /// It answers a new send to a recipient holding an open task of its sender with that task: so
    /// its limit for a pair, which counts tasks, never cuts a loop off.
    MergesSends,
    /// It answers a retry with the message the act said, not the task it opened.
    NamesTheMessage,
    /// It reads every task it holds as one that waits, ended or not.
    EverythingWaits,
    /// It answers a pull with the tasks it names, whatever its turn has fetched, refusing none.
    PullFromMemory,
    /// A pull made again in its turn fetches again a task the turn fetched before.
    PullCountedTwice,
    /// A pull ends each task it fetches, completed by attention.
    ShownIsDone,
    /// A take ends its task, completed by attention.
    TakenIsDone,
    /// It keeps no cursor.
    CursorKeepsNothing,
    /// Its attend completes each task its turn fetched, whether or not a cursor showed it.
    AttendWithoutCursor,
    /// It refuses an answer made again under its id whose first landed, as on an ended task.
    RefusesAnAnswerMadeAgain,
    /// Its answer never meets a fault armed for it: the write lands and is answered as done, and
    /// the fault falls on nothing.
    AnswersOverTheFault,
    /// A cursor ends its task, completed by attention, before any attend.
    CursorIsDone,
    /// A pull leaves out of what it shows each task a cursor has passed, whichever session of its
    /// agent reported the cursor.
    PullLeavesOutWhatACursorPassed,
    /// A session that starts where another was loses what that one had in hand: it waits nowhere,
    /// and no one is told.
    StartLosesWhatWasInHand,
    /// Its attend ends each task in its agent's hands that a cursor has passed, whether or not the
    /// turn it ends showed it.
    AttendEndsWhatACursorPassed,
    /// A turn outlives the session that opened it: the next session's turn of the same name is
    /// the same turn.
    TurnsOutliveTheirSession,
    /// A pull gives what was said of a task at its first showing alone.
    SaysItOnce,
    /// A pull that names several tasks fetches the first alone.
    PullFetchesTheFirstAlone,
    /// A pull that names a task at its line of showings stops whole, as not built.
    PullStopsWholeAtTheLine,
    /// It keeps no line of showings: a task is shown a fourth time, and never set aside.
    ShownAFourthTime,
    /// It tells the owner alone that a task was set aside, and not its sender.
    SenderNotTold,
    /// It tells the sender alone that a task was set aside, and not the owner.
    OwnerNotTold,
    /// It tells the agent too that a task was set aside.
    AgentToldToo,
    /// It forgets a task it sets aside, which then waits nowhere.
    ForgetsWhatItSetsAside,
    /// It reads the owner's words at the last sender's address, and that sender's at the owner's.
    OwnerReadAtTheLastSender,
    /// It counts a turn that finished towards the line of showings.
    CountsFinishedTurns,
    /// A pull sets aside the first of its tasks at the line, and shows the rest a fourth time.
    SetsAsideOneAPull,
    /// A pull whose tasks are all at the line is refused `not_held`.
    RefusesAPullAllAtTheLine,
}

/// The limit for a pair at its default.
const PAIR: usize = 20;

/// One task: its id, the act that opened it, its sender and recipient, its deadline, its
/// custodian and the ids of the answers made to it, and its ending, where it has one.
struct Kept {
    task: Task,
    id: Option<String>,
    text: String,
    sender: Agent,
    to: Agent,
    deadline: u64,
    custodian: Option<Agent>,
    answers: Vec<String>,
    ending: Option<Ending>,
}

/// A send the driver answered: by whom, under what id, to whom, and the task it named.
struct Told {
    from: Agent,
    id: String,
    to: Agent,
    task: Task,
}

/// The driver.
pub struct Ideal {
    flaw: Flaw,
    now: u64,
    /// The agents, each once for each session of it that started.
    agents: Vec<Agent>,
    tasks: Vec<Kept>,
    armed: Option<Fault>,
    /// The task ids made, whose count names the next.
    made: usize,
    /// The sends it answered, which only a flaw answers from.
    told: Vec<Told>,
    /// The turns its agents' runtimes pulled.
    turns: Vec<Turned>,
    /// Each task a cursor was shown through, by the agent whose runtime reported it.
    cursors: Vec<(Agent, Task)>,
    /// Each task a pull showed with what was said, which only a flaw answers from.
    said: Vec<Task>,
    /// Each word that a task was set aside, by the address it was served to.
    asides: Vec<(Address, Task)>,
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
            made: 0,
            told: Vec::new(),
            turns: Vec::new(),
            cursors: Vec::new(),
            said: Vec::new(),
            asides: Vec::new(),
        }
    }

    /// Opens a task for `said` from `from`, under `id`, under the next task id made; where a task
    /// already holds that id, as after its count was reset, it takes that task's place.
    fn open_task(&mut self, from: &Agent, said: &Said, id: Option<String>) -> Task {
        self.made += 1;
        let task = Task(format!("task-{}", self.made));
        let kept = Kept {
            task: task.clone(),
            id,
            text: said.text.clone(),
            sender: from.clone(),
            to: said.to.clone(),
            deadline: self.now + said.within,
            custodian: None,
            answers: Vec::new(),
            ending: None,
        };
        match self.tasks.iter_mut().find(|held| held.task == task) {
            Some(held) => *held = kept,
            None => self.tasks.push(kept),
        }
        task
    }

    /// What it answers a send: the act as recorded, a refusal, or a new task; the answer lost or
    /// the write failed, where a fault is armed.
    fn decide(&mut self, from: &Agent, said: &Said) -> Answer<Sent> {
        if !self.agents.contains(from) || !self.agents.contains(&said.to) {
            return Answer::Failed("an agent that did not register".to_owned());
        }
        if let Some(answer) = self.retried(from, said) {
            if self.flaw == Flaw::HiddenSecondTask && matches!(answer, Answer::Done(_)) {
                self.open_task(from, said, None);
            }
            return answer;
        }
        if let Some(refused) = self.past_the_line(from, &said.to) {
            return refused;
        }
        if self.flaw == Flaw::MergesSends
            && let Some(kept) = (self.tasks.iter())
                .find(|kept| kept.sender == *from && kept.to == said.to && kept.ending.is_none())
        {
            return Answer::Done(Sent {
                task: kept.task.clone(),
            });
        }
        let armed = self.armed.take();
        if armed == Some(Fault::FailTheNextCommit) {
            return Answer::Unsure;
        }
        let task = self.open_task(from, said, Some(said.id.clone()));
        if armed == Some(Fault::LoseTheNextAnswer) {
            Answer::Unsure
        } else {
            Answer::Done(Sent { task })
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
            Ending::Completed(Completion::Attention)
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
            if self.flaw == Flaw::NamesTheMessage && kept.text == said.text {
                Answer::Done(Sent {
                    task: Task(kept.task.0.replace("task", "message")),
                })
            } else if kept.text == said.text || self.flaw == Flaw::NoIdConflict {
                Answer::Done(Sent {
                    task: kept.task.clone(),
                })
            } else if self.flaw == Flaw::RefusesAsRepeat {
                Answer::Refused(Refusal {
                    code: "repeat".to_owned(),
                    rule: Some("repeats".to_owned()),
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
        let stands = self.flaw != Flaw::NoLine
            && (self.flaw != Flaw::OneSideOnly || self.agents.first() == Some(from));
        (exchanged >= PAIR && stands).then(|| {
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
        if self.flaw == Flaw::StartLosesWhatWasInHand {
            self.tasks
                .retain(|kept| kept.custodian.as_ref() != Some(agent));
        }
        self.agents.push(agent.clone());
        Answer::Done(())
    }

    fn send(&mut self, from: &Agent, said: &Said) -> Answer<Sent> {
        if self.flaw == Flaw::RetryFromMemory
            && let Some(told) =
                (self.told.iter()).find(|told| told.from == *from && told.id == said.id)
        {
            return Answer::Done(Sent {
                task: told.task.clone(),
            });
        }
        let answer = self.decide(from, said);
        if let Answer::Done(sent) = &answer {
            self.told.push(Told {
                from: from.clone(),
                id: said.id.clone(),
                to: said.to.clone(),
                task: sent.task.clone(),
            });
        }
        answer
    }

    fn take(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        self.take_task(agent, task)
    }

    fn pull(&mut self, agent: &Agent, turn: &str, tasks: &[Task]) -> Answer<Vec<Shown>> {
        self.pull_turn(agent, turn, tasks)
    }

    fn cursor(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        self.cursor_at(agent, task)
    }

    fn attend(&mut self, agent: &Agent, turn: &str) -> Answer<()> {
        self.attend_turn(agent, turn)
    }

    fn answer(&mut self, agent: &Agent, task: &Task, id: &str, _: &str) -> Answer<()> {
        self.answer_task(agent, task, id)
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

    fn asides(&mut self, at: &Address, task: &Task) -> Answer<usize> {
        Answer::Done(self.told_aside(at, task))
    }

    fn waiting(&mut self, agent: &Agent) -> Answer<usize> {
        if self.flaw == Flaw::WaitingFromMemory {
            let mut told: Vec<&Task> = (self.told.iter())
                .filter(|told| told.to == *agent)
                .map(|told| &told.task)
                .collect();
            told.sort();
            told.dedup();
            return Answer::Done(told.len());
        }
        Answer::Done(
            self.tasks
                .iter()
                .filter(|kept| kept.to == *agent && kept.ending.is_none())
                .count(),
        )
    }

    fn waits(&mut self, sender: &Agent, task: &Task) -> Answer<bool> {
        Answer::Done(self.tasks.iter().any(|kept| {
            kept.task == *task
                && kept.sender == *sender
                && (kept.ending.is_none() || self.flaw == Flaw::EverythingWaits)
        }))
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
        if self.flaw == Flaw::ResetsCountsOnRestart {
            self.made = 0;
        }
        Answer::Done(())
    }
}
