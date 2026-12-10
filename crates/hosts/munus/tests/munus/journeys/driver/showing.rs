// SPDX-License-Identifier: Apache-2.0
//! The driver's signals: a pull into a turn and a cursor shown through a task, each heard through
//! the machine as the agent's own seat, and answered from what the machine kept of it, never from
//! what the journey asked.

use kernel::admit::cursor::Sight;
use kernel::admit::pull::Fetch;
use kernel::saying::turn::{self, Pull, Show};
use kernel::shape::ask::Heard;
use kernel::shape::ledger::{Id, Name, Signalled};
use kernel::shape::parties::Credential;
use kit::{Agent, Answer, Task};

use super::{InProcess, answered, failed, principal, refused, seat};

impl InProcess {
    /// Pulls `tasks` into `agent`'s turn named `name`, through the machine, and answers every
    /// task the turn it kept has fetched, in the turn's order.
    pub(super) fn pulled(&self, agent: &Agent, name: &str, tasks: &[Task]) -> Answer<Vec<Task>> {
        let opened = match self.opened() {
            Ok(opened) => opened,
            Err(answer) => return answer,
        };
        let pull = Pull {
            credential: Credential(agent.0.clone()),
            seat: seat(&agent.0),
            at: seat(&agent.0),
            turn: Name(name.to_owned()),
            fetch: tasks.iter().map(|task| Id(task.0.clone())).collect(),
        };
        match answered(opened.machine.signal::<Fetch>(&principal(&agent.0), &pull)) {
            Ok(Heard {
                kept: Ok(Some(Signalled::Pull { turn: kept, .. })),
                ..
            }) => Answer::Done(
                turn::fetched(&kept)
                    .iter()
                    .map(|fetched| Task(fetched.task.0.clone()))
                    .collect(),
            ),
            Ok(Heard {
                kept: kept @ Err(_),
                ..
            }) => refused(&kept),
            Ok(heard) => Answer::Failed(format!("a pull kept {:?}", heard.kept)),
            Err(failure) => failed(failure),
        }
    }

    /// Reports, through the machine, that `agent`'s runtime has shown `task`: a cursor shown
    /// through it. A cursor the machine heard and kept nothing of is answered as done, as the
    /// machine answers it.
    pub(super) fn shown_through(&self, agent: &Agent, task: &Task) -> Answer<()> {
        let opened = match self.opened() {
            Ok(opened) => opened,
            Err(answer) => return answer,
        };
        let show = Show {
            credential: Credential(agent.0.clone()),
            task: Id(task.0.clone()),
        };
        match answered(opened.machine.signal::<Sight>(&principal(&agent.0), &show)) {
            Ok(Heard {
                kept: Ok(Some(Signalled::Cursor { .. }) | None),
                ..
            }) => Answer::Done(()),
            Ok(Heard {
                kept: kept @ Err(_),
                ..
            }) => refused(&kept),
            Ok(heard) => Answer::Failed(format!("a cursor kept {:?}", heard.kept)),
            Err(failure) => failed(failure),
        }
    }
}
