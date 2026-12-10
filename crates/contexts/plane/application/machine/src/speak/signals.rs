// SPDX-License-Identifier: Apache-2.0
//! A signal as the wire carries it (`wire::Signal`), a pull or a cursor made as an agent's seat,
//! heard as the kernel's (`Pull`, `Show`) and answered in the wire's words: what munus kept of it
//! (`wire::Signalled`), or the plane's refusal with the guard that refused.
//!
//! A pull is made as the seat its `as` names, at the seat its `at` names, or at that same seat
//! where it names none (§4.6). It shows the tasks the turn fetched anew, in the order of the
//! seat's head, so a pull made again shows nothing twice. Each comes with its message as the
//! puller reads it: the seat it was said as, its kind, and what it says, the content its act
//! carried read back as JSON, where the puller reads it at the grade of content and the act
//! carried any. The message of each task a pull names is read before anything is kept, as the
//! seat the pull is made as: a store that fails stops the pull, a task the reader is shown nothing
//! of is left to the kernel, which refuses a pull of a task not held there, and a pull the kernel
//! would keep showing a message the machine could not read, or whose content is no JSON text,
//! stops as not built and keeps nothing.
//!
//! A cursor names no seat in the kernel: the registration that reports it is its principal's at
//! the seat its task is at (§4.6). It answers the position munus holds after it; or none, where
//! the plane keeps nothing of it, a task unknown, not held, not yet on its seat's head, or a
//! principal that does not attend its seat, whatever seat it is made as. One the kernel would keep
//! at a seat other than the one it is made as stops as not built and keeps nothing.
//!
//! A refusal is answered with the reason its code names, and one whose code the wire's registry
//! does not hold stops as not built, naming the code; the kernel refuses a pull before it keeps
//! anything, with nothing due on its way.

use std::collections::BTreeMap;

use kernel::admit::cursor::Sight;
use kernel::admit::pull::Fetch;
use kernel::project::{Read, Reader, Seen, Thing};
use kernel::saying::turn::{self, Pull, Show};
use kernel::shape::ask::{self, Answers, kind};
use kernel::shape::envelope::Kind;
use kernel::shape::ledger::{Id, Name, Signalled as Kept};
use kernel::shape::parties::{Author, Credential, Principal};
use kernel::shape::seats::Seat;
use kernel::shape::turn::Turn;
use store::{Anchor, Beside, Ledger};
use wire::{
    AgentSeat, Content, Cursor, CursorKept, MessageSeen, Natural, PullKept, Refusal, Shown, Signal,
    Signalled, Text,
};

use super::{forms, reason};
use crate::machine::{Failed, Machine};

/// What the machine answers a signal the wire carried, in the wire's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// What munus kept of it: a pull's turn and the tasks it shows, or the position a cursor
    /// leaves.
    Kept(Signalled),
    /// The plane refused it (§8.1): the refusal, its reason the kernel's code, and the guard that
    /// refused, by its name in §6.7, where one did.
    Refused {
        /// The refusal.
        refusal: Refusal,
        /// The guard that refused, where one did.
        rule: Option<Text>,
    },
}

/// What each task a pull names shows of its message, read before the pull, by its id: what is
/// seen of it, or why it could not be read.
type Messages = BTreeMap<Id, Result<MessageSeen, Failed>>;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Hears the signal `signal` as the wire carries it, made by the principal named `principal`,
    /// in the space the machine serves: a pull or a cursor, read as the kernel's, heard
    /// ([`Machine::signal`]), and answered in the wire's words.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, for a signal this version does not know, a seat not written
    /// `<role>/<key>`, a refusal whose code the wire's registry does not hold, and what the module
    /// says stops; and whatever [`Machine::signal`] fails with.
    pub async fn heard(&self, principal: &Text, signal: &Signal) -> Result<Heard, Failed> {
        let acting = Principal(Name(principal.as_str().to_owned()));
        if let Signal::Pull(pull) = signal {
            return self.pulled(principal, &acting, pull).await;
        }
        if let Signal::Cursor(cursor) = signal {
            return self.shown_through(principal, &acting, cursor).await;
        }
        Err(Failed::NotBuilt(format!(
            "the machine hears a pull or a cursor from the wire, and no other signal: {signal:?}"
        )))
    }

    /// Hears a pull, having read the message of each task it names.
    async fn pulled(
        &self,
        principal: &Text,
        acting: &Principal,
        pull: &wire::Pull,
    ) -> Result<Heard, Failed> {
        let space = &self.setting.space;
        let seat = made_as(space, &pull.made_as)?;
        let at = match &pull.at {
            Some(at) => forms::seat(space, at)?,
            None => seat.clone(),
        };
        let fetch: Vec<Id> = (pull.tasks.iter())
            .map(|task| Id(task.as_str().to_owned()))
            .collect();
        let reader = Reader {
            credential: Credential(principal.as_str().to_owned()),
            seat: seat.clone(),
            capacity: None,
        };
        let mut messages = Messages::new();
        for id in &fetch {
            if !messages.contains_key(id) {
                let read = self.message_seen(acting, &reader, id).await;
                messages.insert(id.clone(), stopped(read)?);
            }
        }
        let kernel = Pull {
            credential: reader.credential.clone(),
            seat,
            at,
            turn: Name(pull.turn.as_str().to_owned()),
            fetch,
        };
        let check =
            |heard: &ask::Heard, known: &Answers| showing(heard, known, &messages).map(|_| ());
        let (heard, known) = self
            .signal_checked::<Fetch>(acting, &kernel, &check)
            .await?;
        let Some(shown) = showing(&heard, &known, &messages)? else {
            return answered("pull", &heard);
        };
        Ok(Heard::Kept(Signalled::Pull(shown)))
    }

    /// Hears a cursor.
    async fn shown_through(
        &self,
        principal: &Text,
        acting: &Principal,
        cursor: &Cursor,
    ) -> Result<Heard, Failed> {
        let seat = made_as(&self.setting.space, &cursor.made_as)?;
        let show = Show {
            credential: Credential(principal.as_str().to_owned()),
            task: Id(cursor.task.as_str().to_owned()),
        };
        let check = |heard: &ask::Heard, _: &Answers| match &heard.kept {
            Ok(Some(Kept::Cursor { seat: at, .. })) if *at != seat => {
                Err(Failed::NotBuilt(format!(
                    "a cursor made as `{}` of a task at `{}`: a cursor is kept at the seat its \
                     task is at, and made as that seat",
                    cursor.made_as.seat.as_str(),
                    spelled(at)
                )))
            }
            Ok(_) | Err(_) => Ok(()),
        };
        let (heard, _) = self.signal_checked::<Sight>(acting, &show, &check).await?;
        match &heard.kept {
            Ok(Some(Kept::Cursor { position, .. })) => Ok(Heard::Kept(Signalled::Cursor(
                CursorKept::new(Some(Natural::from(position.0))),
            ))),
            Ok(None) => Ok(Heard::Kept(Signalled::Cursor(CursorKept::new(None)))),
            Ok(Some(other)) => Err(Failed::Fault(format!("a cursor kept {other:?}"))),
            Err(_) => answered("cursor", &heard),
        }
    }

    /// What the message of the task `id` shows to `reader`: the seat it was said as, its kind, and
    /// what it says where `reader` reads it at the grade of content; read as the task, then as the
    /// task a pull shows ([`Machine::read_shown`]).
    async fn message_seen(
        &self,
        acting: &Principal,
        reader: &Reader,
        id: &Id,
    ) -> Result<MessageSeen, Failed> {
        let read = Read {
            reader: reader.clone(),
            of: Thing::Task(id.clone()),
        };
        let found = self.read(acting, &read).await?;
        if !matches!(found, Seen::Task { .. }) {
            return Err(Failed::NotBuilt(format!(
                "the task `{}` a pull names reads as {found:?}",
                id.0
            )));
        }
        let shown = self
            .read_shown(acting, reader, std::slice::from_ref(id))
            .await?;
        let [shown] = shown.as_slice() else {
            return Err(Failed::Fault(format!(
                "the task `{}` a pull names read as {} tasks shown",
                id.0,
                shown.len()
            )));
        };
        let mut seen = message_of(&shown.message)?;
        seen.text = said(&shown.message.id, shown.content.as_deref())?;
        Ok(seen)
    }
}

/// Returns what the message `id` says, as the wire's `text`, from the bytes `content` the store
/// keeps with the act that made it: the content the act carried, as the JSON library wrote it,
/// read back by the wire's reader of a content; none where its reader reads it below the grade of
/// content, and none where the act carried no content, which the store keeps as no bytes.
///
/// # Errors
///
/// Not built, where the bytes are not a JSON text the wire's content reads, such as bytes an act
/// made other than through the wire carried.
fn said(id: &Id, content: Option<&[u8]>) -> Result<Option<Content>, Failed> {
    match content {
        None | Some([]) => Ok(None),
        Some(bytes) => serde_json::from_slice(bytes).map(Some).map_err(|error| {
            Failed::NotBuilt(format!(
                "the content kept with the message `{}` is no JSON text the wire carries: {error}",
                id.0
            ))
        }),
    }
}

/// Returns the seat a signal is made as, written `<role>/<key>`.
fn made_as(space: &kernel::shape::ledger::Space, seat: &AgentSeat) -> Result<Seat, Failed> {
    forms::seat(space, &seat.seat)
}

/// Returns what is seen of `message`: the seat it was said as, and its kind, where it has one.
fn message_of(message: &kernel::shape::saying::Message) -> Result<MessageSeen, Failed> {
    let Author::Principal { seat, .. } = &message.envelope.source.author else {
        return Err(Failed::NotBuilt(format!(
            "the message `{}` was said as no seat, which the wire's message seen does not carry",
            message.id.0
        )));
    };
    let mut seen = MessageSeen::new(text(&spelled(seat))?);
    let Kind::Message(kind) = &message.envelope.kind else {
        return Err(Failed::Fault(format!(
            "the message `{}` is of the kind {:?}",
            message.id.0, message.envelope.kind
        )));
    };
    seen.kind = kind.as_ref().map(|kind| text(&kind.0)).transpose()?;
    Ok(seen)
}

/// Keeps a read of a message that stopped as not built, to be told only where its task is shown,
/// since a task its reader is shown nothing of is the kernel's to refuse; a fault, the store's
/// failures, and an answer not given stop the pull before anything is kept.
fn stopped(read: Result<MessageSeen, Failed>) -> Result<Result<MessageSeen, Failed>, Failed> {
    match read {
        Err(failed @ (Failed::Fault(_) | Failed::Store(_) | Failed::Unsure(_))) => Err(failed),
        Ok(_) | Err(Failed::NotBuilt(_)) => Ok(read),
    }
}

/// Returns the turn a pull kept, and the tasks it fetched anew, in the turn's order: those the
/// turn it read before held not; none where it kept no turn.
fn anew<'a>(heard: &'a ask::Heard, known: &'a Answers) -> Option<(&'a Turn, Vec<&'a Id>)> {
    let Ok(Some(Kept::Pull { turn: kept, .. })) = &heard.kept else {
        return None;
    };
    let before = (known.get::<kind::Turn>(&turn::key(kept)))
        .and_then(Option::as_ref)
        .map_or(&[][..], turn::fetched);
    let fetched = (turn::fetched(kept).iter())
        .filter(|fetched| !before.iter().any(|was| was.task == fetched.task))
        .map(|fetched| &fetched.task)
        .collect();
    Some((kept, fetched))
}

/// Returns what a pull the kernel decided as `heard`, on `known`, keeps in the wire's words: its
/// turn, and each task it fetched anew with its message from `messages`; none where it kept no
/// turn.
///
/// # Errors
///
/// Why a message of a task it fetched anew could not be read, or not built where none was; and a
/// fault, where an id is no text.
fn showing(
    heard: &ask::Heard,
    known: &Answers,
    messages: &Messages,
) -> Result<Option<PullKept>, Failed> {
    let Some((kept, fetched)) = anew(heard, known) else {
        return Ok(None);
    };
    let mut shown = Vec::new();
    for id in fetched {
        let message = match messages.get(id) {
            Some(Ok(message)) => message.clone(),
            Some(Err(failed)) => return Err(failed.clone()),
            None => {
                return Err(Failed::NotBuilt(format!(
                    "a pull fetched the task `{}`, which it did not name",
                    id.0
                )));
            }
        };
        shown.push(Shown::new(text(&id.0)?, message));
    }
    let (_, _, name) = turn::key(kept);
    Ok(Some(PullKept::new(text(&name.0)?, shown)))
}

/// Returns the wire's answer to a signal named `what` the kernel heard as `heard`, which kept no
/// turn or position: its refusal, or a fault.
fn answered(what: &str, heard: &ask::Heard) -> Result<Heard, Failed> {
    match &heard.kept {
        Err(refusal) => {
            let (refusal, rule) = reason("signal", refusal)?;
            Ok(Heard::Refused { refusal, rule })
        }
        Ok(kept) => Err(Failed::Fault(format!("a {what} kept {kept:?}"))),
    }
}

/// Returns a seat written as the wire writes it, `<role>/<key>`.
fn spelled(seat: &Seat) -> String {
    format!("{}/{}", seat.role.0, seat.point.0)
}

/// Returns `value` as the wire's text.
fn text(value: &str) -> Result<Text, Failed> {
    Text::new(value).map_err(|error| Failed::Fault(format!("a text `{value}`: {error}")))
}
