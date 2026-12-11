// SPDX-License-Identifier: Apache-2.0
//! The showing in the driver in memory: a take moves custody, which stays with the agent when a
//! new session of it starts; a pull fetches held tasks into an open turn of its session, each
//! once, and shows them with what was said; a cursor passes a held task and every task before it
//! at its address, whichever session reported it; an attend ends its session's turn and completes
//! each task the turn fetched that a cursor passed and no answer took on; an answer completes its
//! task, and one made again under its id is the one act. Each answer is read from what it holds,
//! but where a flaw says otherwise; a fault armed falls on a pull's keep or an answer's write.

use munus_kit::{Agent, Answer, Completion, Ending, Fault, Refusal, Shown, Task};

use super::{Flaw, Ideal, Kept};

/// A turn of an agent's runtime: whose, which of its sessions opened it, its name, what it
/// fetched, and whether it has ended.
pub struct Turned {
    agent: Agent,
    session: usize,
    name: String,
    fetched: Vec<Task>,
    ended: bool,
}

/// A refusal with `code`, and no rule.
fn refusal<T>(code: &str) -> Answer<T> {
    Answer::Refused(Refusal {
        code: code.to_owned(),
        rule: None,
    })
}

impl Ideal {
    /// The open task `task` that `agent`'s runtime holds.
    fn held(&mut self, agent: &Agent, task: &Task) -> Option<&mut Kept> {
        self.tasks.iter_mut().find(|kept| {
            kept.task == *task && kept.ending.is_none() && kept.custodian.as_ref() == Some(agent)
        })
    }

    /// Which of `agent`'s sessions is the one at its address: how many have started there.
    fn session(&self, agent: &Agent) -> usize {
        self.agents.iter().filter(|held| *held == agent).count()
    }

    /// Where the turn `name` of `agent`'s session stands among the turns, where it was opened.
    fn turn(&self, agent: &Agent, name: &str) -> Option<usize> {
        let session = self.session(agent);
        self.turns.iter().position(|turn| {
            turn.agent == *agent
                && turn.name == name
                && (turn.session == session || self.flaw == Flaw::TurnsOutliveTheirSession)
        })
    }

    /// Whether a cursor that `agent`'s runtime reported, in any of its sessions, has passed `task`:
    /// shown through it, or through a task sent to the same address after it.
    fn passed(&self, agent: &Agent, task: &Task) -> bool {
        let place = |task: &Task| self.tasks.iter().position(|kept| kept.task == *task);
        (self.cursors.iter()).any(|(by, through)| {
            by == agent && place(task).is_some_and(|at| place(through) >= Some(at))
        })
    }

    /// Takes the open task `task`, addressed to `agent`, into its runtime's custody.
    pub(super) fn take_task(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        let flaw = self.flaw;
        let Some(kept) = (self.tasks.iter_mut())
            .find(|kept| kept.task == *task && kept.to == *agent && kept.ending.is_none())
        else {
            return refusal("not_owed");
        };
        kept.custodian = Some(agent.clone());
        if flaw == Flaw::TakenIsDone {
            kept.ending = Some(Ending::Completed(Completion::Attention));
        }
        Answer::Done(())
    }

    /// Pulls `tasks` into `agent`'s turn `name`, and answers what the turn has fetched, each task
    /// with what was said; refused where the turn has ended or a task is not held.
    pub(super) fn pull_turn(
        &mut self,
        agent: &Agent,
        name: &str,
        tasks: &[Task],
    ) -> Answer<Vec<Shown>> {
        let answer = self.pulled(agent, name, tasks);
        if self.flaw == Flaw::PullFromMemory {
            return Answer::Done(self.showing(tasks));
        }
        answer
    }

    /// Each of `tasks`, with what was said.
    fn showing(&mut self, tasks: &[Task]) -> Vec<Shown> {
        let shown = (tasks.iter())
            .map(|task| Shown {
                task: task.clone(),
                text: (self.tasks.iter())
                    .find(|kept| kept.task == *task)
                    .filter(|_| self.flaw != Flaw::SaysItOnce || !self.said.contains(task))
                    .map(|kept| kept.text.clone()),
            })
            .collect();
        self.said.extend_from_slice(tasks);
        shown
    }

    /// The pull, as it is kept.
    fn pulled(&mut self, agent: &Agent, name: &str, tasks: &[Task]) -> Answer<Vec<Shown>> {
        let turn = self.turn(agent, name);
        if turn.is_some_and(|at| self.turns[at].ended) {
            return refusal("turn_ended");
        }
        if !tasks.iter().all(|task| self.held(agent, task).is_some()) {
            return refusal("not_held");
        }
        let armed = self.armed.take();
        if armed == Some(Fault::FailTheNextCommit) {
            return Answer::Unsure;
        }
        let session = self.session(agent);
        let at = turn.unwrap_or_else(|| {
            self.turns.push(Turned {
                agent: agent.clone(),
                session,
                name: name.to_owned(),
                fetched: Vec::new(),
                ended: false,
            });
            self.turns.len() - 1
        });
        let fetch = if self.flaw == Flaw::PullFetchesTheFirstAlone {
            tasks.get(..1).unwrap_or(tasks)
        } else {
            tasks
        };
        for task in fetch {
            let fetched = &mut self.turns[at].fetched;
            if !fetched.contains(task) || self.flaw == Flaw::PullCountedTwice {
                fetched.push(task.clone());
            }
            if self.flaw == Flaw::ShownIsDone
                && let Some(kept) = self.held(agent, task)
            {
                kept.ending = Some(Ending::Completed(Completion::Attention));
            }
        }
        if armed == Some(Fault::LoseTheNextAnswer) {
            return Answer::Unsure;
        }
        let mut shows = self.turns[at].fetched.clone();
        if self.flaw == Flaw::PullLeavesOutWhatACursorPassed {
            shows.retain(|task| !self.passed(agent, task));
        }
        Answer::Done(self.showing(&shows))
    }

    /// Keeps a cursor of `agent`'s runtime shown through `task`, where it holds it; keeps nothing
    /// otherwise.
    pub(super) fn cursor_at(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        if self.flaw != Flaw::CursorKeepsNothing && self.held(agent, task).is_some() {
            self.cursors.push((agent.clone(), task.clone()));
        }
        if self.flaw == Flaw::CursorIsDone
            && let Some(kept) = self.held(agent, task)
        {
            kept.ending = Some(Ending::Completed(Completion::Attention));
        }
        Answer::Done(())
    }

    /// Ends `agent`'s open turn `name`, completing by attention each task it fetched that a cursor
    /// passed and no answer took on.
    pub(super) fn attend_turn(&mut self, agent: &Agent, name: &str) -> Answer<()> {
        let Some(at) = self.turn(agent, name).filter(|at| !self.turns[*at].ended) else {
            return refusal("no_such_turn");
        };
        self.turns[at].ended = true;
        let ends = if self.flaw == Flaw::AttendEndsWhatACursorPassed {
            self.tasks.iter().map(|kept| kept.task.clone()).collect()
        } else {
            self.turns[at].fetched.clone()
        };
        for task in ends {
            let shown = self.passed(agent, &task) || self.flaw == Flaw::AttendWithoutCursor;
            if let Some(kept) = self.held(agent, &task)
                && shown
                && kept.answers.is_empty()
            {
                kept.ending = Some(Ending::Completed(Completion::Attention));
            }
        }
        Answer::Done(())
    }

    /// Answers `task` as `agent` under `id`: the one act where that id answered it before; else
    /// the answer completes the open task, refused where it has ended.
    pub(super) fn answer_task(&mut self, agent: &Agent, task: &Task, id: &str) -> Answer<()> {
        let retried = self.flaw != Flaw::RefusesAnAnswerMadeAgain;
        let over = self.flaw == Flaw::AnswersOverTheFault;
        let Some(kept) =
            (self.tasks.iter_mut()).find(|kept| kept.task == *task && kept.to == *agent)
        else {
            return refusal("not_owed");
        };
        if retried && kept.answers.iter().any(|made| made == id) {
            return Answer::Done(());
        }
        if kept.ending.is_some() {
            return refusal("task_ended");
        }
        match self.armed.take().filter(|_| !over) {
            Some(Fault::FailTheNextCommit) => Answer::Unsure,
            armed @ (Some(Fault::LoseTheNextAnswer) | None) => {
                kept.answers.push(id.to_owned());
                kept.ending = Some(Ending::Completed(Completion::Answer));
                if armed.is_some() {
                    Answer::Unsure
                } else {
                    Answer::Done(())
                }
            }
        }
    }
}
