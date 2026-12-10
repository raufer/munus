// SPDX-License-Identifier: Apache-2.0
//! The showing in the driver in memory: a take moves custody; a pull fetches held tasks into an
//! open turn, each once; a cursor marks a held task shown; an attend ends its turn and completes
//! each task the turn fetched that a cursor showed and no answer took on; an answer completes its
//! task, and one made again under its id is the one act. Each answer is read from what it holds,
//! but where a flaw says otherwise; a fault armed falls on a pull's keep or an answer's write.

use munus_kit::{Agent, Answer, Completion, Ending, Fault, Refusal, Task};

use super::{Flaw, Ideal, Kept};

/// A turn of an agent's runtime: whose, its name, what it fetched, and whether it has ended.
pub struct Turned {
    agent: Agent,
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

    /// Pulls `tasks` into `agent`'s turn `name`, and answers what the turn has fetched; refused
    /// where the turn has ended or a task is not held.
    pub(super) fn pull_turn(
        &mut self,
        agent: &Agent,
        name: &str,
        tasks: &[Task],
    ) -> Answer<Vec<Task>> {
        let answer = self.pulled(agent, name, tasks);
        if self.flaw == Flaw::PullFromMemory {
            return Answer::Done(tasks.to_vec());
        }
        answer
    }

    /// The pull, as it is kept.
    fn pulled(&mut self, agent: &Agent, name: &str, tasks: &[Task]) -> Answer<Vec<Task>> {
        let turn = (self.turns.iter()).position(|turn| turn.agent == *agent && turn.name == name);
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
        let at = turn.unwrap_or_else(|| {
            self.turns.push(Turned {
                agent: agent.clone(),
                name: name.to_owned(),
                fetched: Vec::new(),
                ended: false,
            });
            self.turns.len() - 1
        });
        for task in tasks {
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
            Answer::Unsure
        } else {
            Answer::Done(self.turns[at].fetched.clone())
        }
    }

    /// Marks `task` shown by `agent`'s runtime, where it holds it; keeps nothing otherwise.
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
    /// showed and no answer took on.
    pub(super) fn attend_turn(&mut self, agent: &Agent, name: &str) -> Answer<()> {
        let Some(at) = (self.turns.iter())
            .position(|turn| turn.agent == *agent && turn.name == name && !turn.ended)
        else {
            return refusal("no_such_turn");
        };
        self.turns[at].ended = true;
        for task in self.turns[at].fetched.clone() {
            let shown = self.cursors.contains(&(agent.clone(), task.clone()))
                || self.flaw == Flaw::AttendWithoutCursor;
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
