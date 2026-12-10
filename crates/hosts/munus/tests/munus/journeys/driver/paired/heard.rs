// SPDX-License-Identifier: Apache-2.0
//! The paired driver's signals and reads: a pull, a cursor, and the reads of endings, of a seat's
//! waiting tasks and of whether a task waits, each made in both spaces and compared.

use kernel::admit::cursor::Sight;
use kernel::project::{Seen, Thing};
use kernel::saying::task::Position;
use kernel::saying::turn::Show;
use kernel::shape::ledger::{Id, Signalled};
use kernel::shape::parties::Credential;
use kernel::shape::turn::Item;
use kit::{Agent, Answer, Completion, Driver, Ending, Refusal, Task};
use machine::{Failed, Heard};
use serde_json::{Value, json};
use wire::Open;

use super::{Paired, ShownAs, at, kit_refusal, machine_of, text, unanswered};
use crate::journeys::driver::{answered, failed, principal, seat};

impl Paired {
    /// Pulls in both spaces, comparing what the wire shows with what the turn in process has
    /// fetched that no cursor has passed, and answers the tasks the wire shows.
    pub(super) fn pulled(
        &mut self,
        agent: &Agent,
        name: &str,
        tasks: &[Task],
    ) -> Answer<Vec<Task>> {
        let kernel = match self.kernel.pull(agent, name, tasks) {
            Answer::Done(fetched) => self.unshown(agent, &fetched),
            other @ (Answer::Refused(_)
            | Answer::Unsure
            | Answer::Failed(_)
            | Answer::NotBuilt(_)) => unanswered(&other),
        };
        let ids: Vec<&str> = tasks.iter().map(|task| task.0.as_str()).collect();
        let line = json!({"pull": {"as": {"seat": at(&agent.0)}, "turn": name, "tasks": ids}});
        let signal: wire::Signal = serde_json::from_value(line).unwrap();
        let wired = answered(machine_of(&self.wired).heard(&text(&agent.0), &signal));
        let came: Answer<Vec<ShownAs>> = match wired {
            Ok(Heard::Kept(wire::Signalled::Pull(kept))) => Answer::Done(
                (kept.shown.iter())
                    .map(|shown| {
                        let kind = shown
                            .message
                            .kind
                            .as_ref()
                            .map(|kind| kind.as_str().to_owned());
                        let author = shown.message.author.as_str().to_owned();
                        let said = shown.message.text.as_ref().map(|text| text.value().clone());
                        (shown.task.as_str().to_owned(), author, kind, said)
                    })
                    .collect(),
            ),
            Ok(Heard::Refused { refusal, rule }) => {
                Answer::Refused(kit_refusal(&refusal, rule.as_ref()))
            }
            Ok(other) => Answer::Failed(format!("a pull kept {other:?}")),
            Err(error) => failed(error),
        };
        self.compare(("pull", "pull"), &kernel, &came);
        match came {
            Answer::Done(shown) => {
                Answer::Done(shown.into_iter().map(|(task, ..)| Task(task)).collect())
            }
            other @ (Answer::Refused(_)
            | Answer::Unsure
            | Answer::Failed(_)
            | Answer::NotBuilt(_)) => unanswered(&other),
        }
    }

    /// Reports a cursor in both spaces, comparing the position each holds after it, and answers
    /// the wired space's.
    pub(super) fn shown_through(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        let show = Show {
            credential: Credential(agent.0.clone()),
            task: Id(task.0.clone()),
        };
        let kernel =
            match answered(machine_of(&self.kernel).signal::<Sight>(&principal(&agent.0), &show)) {
                Ok(heard) => match heard.kept {
                    Ok(Some(Signalled::Cursor { position, .. })) => Answer::Done(Some(position.0)),
                    Ok(None) => Answer::Done(None),
                    Ok(Some(other)) => Answer::Failed(format!("a cursor kept {other:?}")),
                    Err(refusal) => Answer::Refused(Refusal {
                        code: refusal.code.0,
                        rule: refusal.rule.map(|rule| rule.0),
                    }),
                },
                Err(error) => failed(error),
            };
        if let Answer::Done(Some(position)) = &kernel {
            self.through.insert(agent.0.clone(), *position);
        }
        let line = json!({"cursor": {"as": {"seat": at(&agent.0)}, "task": task.0}});
        let signal: wire::Signal = serde_json::from_value(line).unwrap();
        let wired = match answered(machine_of(&self.wired).heard(&text(&agent.0), &signal)) {
            Ok(Heard::Kept(wire::Signalled::Cursor(kept))) => {
                Answer::Done(kept.kept.map(|kept| kept.get()))
            }
            Ok(Heard::Refused { refusal, rule }) => {
                Answer::Refused(kit_refusal(&refusal, rule.as_ref()))
            }
            Ok(other) => Answer::Failed(format!("a cursor kept {other:?}")),
            Err(error) => failed(error),
        };
        self.compare(("cursor", "cursor"), &kernel, &wired);
        match wired {
            Answer::Done(_) => Answer::Done(()),
            other @ (Answer::Refused(_)
            | Answer::Unsure
            | Answer::Failed(_)
            | Answer::NotBuilt(_)) => unanswered(&other),
        }
    }

    /// Reads the endings served in both spaces, and answers the wired space's.
    pub(super) fn endings_both(&mut self, agent: &Agent, task: &Task) -> Answer<Vec<Ending>> {
        let kernel = self.kernel.endings(agent, task);
        let wired = self.endings_seen(agent, task);
        self.compare(("endings", "endings"), &kernel, &wired);
        wired
    }

    /// Reads a seat's waiting tasks in both spaces, and answers the wired space's.
    pub(super) fn waiting_both(&mut self, agent: &Agent) -> Answer<usize> {
        let kernel = self.kernel.waiting(agent);
        let wired = match self.viewed(agent, &json!({"seat": at(&agent.0)})) {
            Ok(Some(wire::Seen::Seat(seen))) => {
                usize::try_from(seen.unattended.get().saturating_add(seen.gated.get())).map_or_else(
                    |_| Answer::Failed(format!("a seat read as {seen:?}")),
                    Answer::Done,
                )
            }
            Ok(other) => Answer::Failed(format!("a seat read as {other:?}")),
            Err(error) => failed(error),
        };
        self.compare(("waiting", "waiting"), &kernel, &wired);
        wired
    }

    /// Reads whether a task waits in both spaces, and answers the wired space's.
    pub(super) fn waits_both(&mut self, sender: &Agent, task: &Task) -> Answer<bool> {
        let kernel = self.kernel.waits(sender, task);
        let wired = match self.viewed(sender, &json!({"task": task.0})) {
            Ok(Some(wire::Seen::Task(seen))) => Answer::Done(seen.unattended),
            Ok(None) => Answer::Done(false),
            Ok(other) => Answer::Failed(format!("a task read as {other:?}")),
            Err(error) => failed(error),
        };
        self.compare(("waits", "waits"), &kernel, &wired);
        wired
    }

    /// What the wire is to show of the tasks `fetched` a turn of `agent` has fetched in process:
    /// those its head was served past the position of its last cursor, in the head's order, that
    /// read in process as taken or worked on, each with its message said as its sender's seat, of
    /// no kind, saying the text its sender sent.
    fn unshown(&self, agent: &Agent, fetched: &[Task]) -> Answer<Vec<ShownAs>> {
        let head = match self.kernel.read(agent, Thing::Head(seat(&agent.0))) {
            Ok(Seen::Head(head)) => head,
            Ok(other) => return Answer::Failed(format!("a head read as {other:?}")),
            Err(answer) => return answer,
        };
        let through = self.through.get(&agent.0).copied().unwrap_or_default();
        let shown = (1..)
            .zip(&head)
            .filter(|(place, served)| *place > through && served.word == Item::Task)
            .map(|(_, served)| Task(served.fact.0.clone()))
            .filter(|task| fetched.contains(task))
            .filter(|task| {
                let read = self
                    .kernel
                    .read::<()>(agent, Thing::Task(Id(task.0.clone())));
                matches!(
                    read,
                    Ok(Seen::Task {
                        position: Position::Taken | Position::Working,
                        ..
                    })
                )
            })
            .map(|task| {
                let (sender, said) = self.senders.get(&task.0).cloned().unwrap_or_default();
                (task.0, at(&sender), None, Some(Value::String(said)))
            });
        Answer::Done(shown.collect())
    }

    /// Reads `thing`, as the wire writes it, by `agent` as its own seat, through the wire.
    fn viewed(&self, agent: &Agent, thing: &Value) -> Result<Option<wire::Seen>, Failed> {
        let read = json!({"as": {"seat": at(&agent.0)}, "of": thing});
        let read: wire::Read = serde_json::from_value(read).unwrap();
        answered(machine_of(&self.wired).viewed(&text(&agent.0), &read))
    }

    /// Each ending of `task` that `agent` has been served, read through the wire: its head, then
    /// the task.
    fn endings_seen(&self, agent: &Agent, task: &Task) -> Answer<Vec<Ending>> {
        let served = match self.viewed(agent, &json!({"head": at(&agent.0)})) {
            Ok(Some(wire::Seen::Head(head))) => (head.items.iter())
                .filter(|item| {
                    item.word == Open::Known(wire::Item::Ending) && item.fact.as_str() == task.0
                })
                .count(),
            Ok(other) => return Answer::Failed(format!("a head read as {other:?}")),
            Err(error) => return failed(error),
        };
        if served == 0 {
            return Answer::Done(Vec::new());
        }
        match self.viewed(agent, &json!({"task": task.0})) {
            Ok(Some(wire::Seen::Task(seen))) => match ending(&seen) {
                Some(ending) => Answer::Done(vec![ending; served]),
                None => Answer::Failed(format!("a task served as ended read as {seen:?}")),
            },
            Ok(other) => Answer::Failed(format!("a task served as ended read as {other:?}")),
            Err(error) => failed(error),
        }
    }
}

/// The kit's word for how a task the wire shows ended, where it has.
fn ending(seen: &wire::TaskSeen) -> Option<Ending> {
    let known = |ending| seen.ending == Some(Open::Known(ending));
    let detail = |detail| seen.detail == Some(Open::Known(detail));
    if known(wire::Ending::Completed) {
        return [
            (wire::Detail::Answer, Completion::Answer),
            (wire::Detail::Attention, Completion::Attention),
            (wire::Detail::Report, Completion::Report),
        ]
        .into_iter()
        .find(|(word, _)| detail(*word))
        .map(|(_, by)| Ending::Completed(by));
    }
    [
        (wire::Ending::Refused, Ending::Refused),
        (wire::Ending::Canceled, Ending::Canceled),
        (wire::Ending::Expired, Ending::Expired),
    ]
    .into_iter()
    .find(|(word, _)| known(*word))
    .map(|(_, ending)| ending)
}
