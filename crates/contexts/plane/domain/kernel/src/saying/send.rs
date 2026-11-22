// SPDX-License-Identifier: Apache-2.0
//! A send to one seat (§4.1, §4.2, §4.6, §10): what it states, and what it opens; and the message
//! any act leaves, about a fact or about nothing. A send about an open task by one of its two
//! parties to the other opens nothing: it joins the task (`saying::joined`).

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use crate::saying::parent::Said;
use crate::shape::envelope::{About, Declared, End, Envelope, Kind, Label, Lifetime, Source};
use crate::shape::ledger::{Amount, Budget, Digest, Generation, Id, Meter, Name, Time};
use crate::shape::machine::{Audience, Grade, Timing};
use crate::shape::parties::{Author, Party};
use crate::shape::rules::Scope;
use crate::shape::saying::{Line, Message, Rest, SetDefault};
use crate::shape::seats::Seat;
use crate::shape::task::{History, Pause, Stamp, Task, Waiting};
use crate::shape::turn::{Item, Served};

/// A `send` to one seat (§4.2, §7, §10): its address, the digest of its content, which the plane
/// compares and never reads, the deadline its author stated, the budget it gives its task on each
/// meter (§1.5), what it said of its turn and the parent it named, the time its author stated
/// as its expiry, should it wait at a gate (§5), the fact it is about, a time to reply by (§4.3),
/// how many copies its address is given, and the line its copies close as a set by (§4.7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Send {
    /// The seat it is to.
    pub to: Seat,
    /// The digest of its content.
    pub content: Digest,
    /// The deadline its author stated, where it stated one.
    pub deadline: Option<Time>,
    /// The time its author stated as its expiry, where it stated one: when it expires, should a
    /// rule gate it (§5).
    pub expires: Option<Time>,
    /// The amount it gives its task on each meter it names, in the order it names them.
    pub budget: Vec<(Meter, Amount)>,
    /// What it said of its turn, where it said anything (§10).
    pub turn: Option<Said>,
    /// The parent it named among what its turn fetched, where it named one (§10).
    pub parent: Option<Id>,
    /// The fact it is about, where it is about one: a message about a fact is in that fact's
    /// thread, and one about nothing starts its own (§4.1).
    pub about: Option<Id>,
    /// The time to reply by it names, where it names one: a custodian's joined message that names
    /// one is a question (§4.3).
    pub reply_by: Option<Time>,
    /// How many tasks its address is given, 1 by default: above 1, that many copies at the seat
    /// (§4.7).
    pub copies: u32,
    /// How its copies close together as a set, where it states a line (§4.7); without one, each
    /// copy ends by itself.
    pub set: Option<Closing>,
}

/// How a send's copies close together as a set (§4.7): its line, what the close does to the copies
/// still open, and its default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Closing {
    /// Its line.
    pub line: Line,
    /// What the close does to the copies still open: `cancel` by default.
    pub rest: Rest,
    /// What follows for an act gated after the close where the set ends `refused` or `expired`:
    /// `stop` by default.
    pub default: SetDefault,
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
/// makes for its message and its task, the budgets its task carries, each stamped with the task
/// it was drawn on, its parent, and what its task is stamped with.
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
    /// Its parent: the task its turn fetched, where it has one (§10).
    pub parent: Option<Id>,
    /// What its task is stamped with (§1.5, §6.7).
    pub stamp: Stamp,
    /// The set its copies close as, where it states a line: each copy is then owed to the plane
    /// (§4.7).
    pub set: Option<Id>,
}

/// Who leaves a message, and about what (§4.1): the act and its author, the seat it is said as,
/// the party it is to, and the fact it is about, where it is about one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saying<'a> {
    /// The act's id.
    pub act: &'a Id,
    /// Its author.
    pub author: &'a Author,
    /// The seat it is said as.
    pub from: &'a Seat,
    /// The seat it is to.
    pub to: &'a Seat,
    /// The fact it is about, where it is about one.
    pub about: Option<&'a Id>,
}

/// Returns the envelope of what `saying` makes at `now`, of `kind`, with `ends` (§1.2, §8.1, step
/// 3): its stakeholders are the seat it is said as, owed, and the seat it is to, owing; nobody else
/// sees it, at no grade beyond theirs; it moves the fact it is about, where it is about one.
#[must_use]
pub fn envelope(saying: &Saying<'_>, kind: Kind, ends: Vec<End>, now: Time) -> Envelope {
    Envelope {
        kind,
        source: Source {
            act: saying.act.clone(),
            author: saying.author.clone(),
            behalf: None,
            parent: None,
            epochs: Vec::new(),
        },
        parties: vec![
            (Label::Creditor, Party::Seat(saying.from.clone())),
            (Label::Debtor, Party::Seat(saying.to.clone())),
        ],
        scope: Scope::Space(saying.to.space.clone()),
        about: saying.about.map(|fact| About {
            fact: fact.clone(),
            generation: None,
            digest: None,
        }),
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
    }
}

/// Returns the message `saying` leaves under the id `id` at `now`, of `kind`, with the digest of
/// `content` (§4.1): written once, in the thread of the fact it is about, or starting one of its
/// own.
#[must_use]
pub fn message(
    saying: &Saying<'_>,
    id: Id,
    kind: Option<Name>,
    content: Digest,
    now: Time,
) -> Message {
    let thread = Name(saying.about.unwrap_or(&id).0.clone());
    Message {
        envelope: envelope(saying, Kind::Message(kind), Vec::new(), now),
        to: Party::Seat(saying.to.clone()),
        thread,
        synopsis: None,
        content,
        id,
    }
}

/// Returns what `send`, made as `by` says, opens at `now`: one message, to the address, in the
/// thread of the fact it is about, or starting one of its own (§4.1); and one task, the address's
/// copy, about the same fact, waiting with the plane, its deadline the sender's or else
/// [`DEADLINE`] from now, which fixes its own length (§4.2, §4.3), served to the address's head as
/// a `task` (§4.6), carrying the budgets the send gives it, as admission stamped them (§1.5), under
/// its parent, with its stamp and the turn its send named (§10).
#[must_use]
pub fn opened(send: &Send, by: Sent, now: Time) -> Opened {
    let deadline = send
        .deadline
        .unwrap_or(Time(now.0.saturating_add(DEADLINE.0)));
    let saying = Saying {
        act: &by.act,
        author: &by.author,
        from: &by.sender,
        to: &send.to,
        about: send.about.as_ref(),
    };
    let message = message(&saying, by.message.clone(), None, send.content.clone(), now);
    let mut owed = envelope(
        &saying,
        Kind::Task(None),
        vec![End::Deadline(deadline)],
        now,
    );
    owed.declared.budgets = by.budgets;
    owed.source.parent = by.parent;
    let turn = match &send.turn {
        Some(Said::Turn(turn)) => Some(turn.clone()),
        Some(Said::None) | None => None,
    };
    let task = Task::Waiting(Waiting {
        id: by.task.clone(),
        envelope: owed,
        message: by.message,
        to: send.to.clone(),
        taken_on: None,
        aside: None,
        history: Box::new(History {
            stamp: by.stamp,
            turn,
            pause: Pause {
                length: Time(deadline.0.saturating_sub(now.0)),
                ..Pause::default()
            },
            set: by.set,
            ..History::default()
        }),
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
