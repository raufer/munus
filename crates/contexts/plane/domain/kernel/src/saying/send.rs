// SPDX-License-Identifier: Apache-2.0
//! A send to one seat (§4.1, §4.2, §4.6): what it states, and what it opens.

use alloc::vec;
use alloc::vec::Vec;

use crate::shape::envelope::{Declared, End, Envelope, Kind, Label, Lifetime, Source};
use crate::shape::ledger::{Amount, Budget, Digest, Generation, Id, Meter, Name, Time};
use crate::shape::machine::{Audience, Grade, Timing};
use crate::shape::parties::{Author, Party};
use crate::shape::rules::Scope;
use crate::shape::saying::Message;
use crate::shape::seats::Seat;
use crate::shape::task::{Task, Waiting};
use crate::shape::turn::{Item, Served};

/// A `send` to one seat (§4.2, §7): its address, the digest of its content, which the plane
/// compares and never reads, the deadline its author stated, and the budget it gives its task on
/// each meter (§1.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Send {
    /// The seat it is to.
    pub to: Seat,
    /// The digest of its content.
    pub content: Digest,
    /// The deadline its author stated, where it stated one.
    pub deadline: Option<Time>,
    /// The amount it gives its task on each meter it names, in the order it names them.
    pub budget: Vec<(Meter, Amount)>,
}

/// A task's deadline where its sender and its kind state none: fourteen days (§4.2).
pub const DEADLINE: Time = Time(14 * 24 * 60 * 60);

/// What a send to one seat opens (§4.1, §4.2, §4.6): the message, its task waiting at the
/// address, and the `task` served to the address's head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    /// The message.
    pub message: Message,
    /// Its task.
    pub task: Task,
    /// What it serves to the address's head.
    pub served: Served,
}

/// Who and what a send is: the act's id and author, the seat it is made as, the ids the plane
/// makes for its message and its task, and the budgets its task carries, each stamped with the
/// task it was drawn on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    /// The act's id.
    pub act: Id,
    /// Its author.
    pub author: Author,
    /// The seat it is made as: the task's sender.
    pub sender: Seat,
    /// The message's id.
    pub message: Id,
    /// The task's id.
    pub task: Id,
    /// The budget its task carries on each meter, with the task it was drawn on (§1.5).
    pub budgets: Vec<Budget>,
}

/// Returns what `send`, made as `by` says, opens at `now`: one message, to the address, about
/// nothing, so that it starts a thread of its own (§4.1); and one task, the address's copy, waiting
/// with the plane, its deadline the sender's or else [`DEADLINE`] from now (§4.2), served to the
/// address's head as a `task` (§4.6), carrying the budgets the send gives it, as admission
/// stamped them (§1.5). Its stakeholders are its sender, owed, and its address,
/// owing; and nobody else sees it, at no grade beyond theirs (§8.1, step 3).
#[must_use]
pub fn opened(send: &Send, by: Sent, now: Time) -> Opened {
    let deadline = send
        .deadline
        .unwrap_or(Time(now.0.saturating_add(DEADLINE.0)));
    let envelope = |kind: Kind, ends: Vec<End>| Envelope {
        kind,
        source: Source {
            act: by.act.clone(),
            author: by.author.clone(),
            behalf: None,
            parent: None,
            epochs: Vec::new(),
        },
        parties: vec![
            (Label::Creditor, Party::Seat(by.sender.clone())),
            (Label::Debtor, Party::Seat(send.to.clone())),
        ],
        scope: Scope::Space(send.to.space.clone()),
        about: None,
        audience: Audience {
            parties: Vec::new(),
            grade: Grade::Content,
            timing: Timing::Now,
        },
        lifetime: Lifetime {
            started: now,
            generation: Generation(1),
            ends,
        },
        declared: Declared::default(),
        observed: Vec::new(),
        evidence: Vec::new(),
        serves: None,
    };
    let message = Message {
        id: by.message.clone(),
        envelope: envelope(Kind::Message(None), Vec::new()),
        to: Party::Seat(send.to.clone()),
        thread: Name(by.message.0.clone()),
        synopsis: None,
        content: send.content.clone(),
    };
    let mut owed = envelope(Kind::Task(None), vec![End::Deadline(deadline)]);
    owed.declared.budgets = by.budgets;
    let task = Task::Waiting(Waiting {
        id: by.task.clone(),
        envelope: owed,
        message: by.message,
        to: send.to.clone(),
        taken_on: None,
    });
    Opened {
        message,
        task,
        served: Served {
            seat: send.to.clone(),
            word: Item::Task,
            fact: by.task,
        },
    }
}
