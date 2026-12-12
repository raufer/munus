// SPDX-License-Identifier: Apache-2.0
//! The leaf `pull`: what a session shows as a turn opens. A pull of new work reads the seat's
//! `waiting`, takes each task new to the session, each through its retry kept first, then pulls
//! them into the open turn; `munus pull <task>` pulls the task named, which shows it whole again.
//!
//! A turn is named `<nonce>-<count>`: the session's 64 random bits, drawn at its start, then a
//! count, so no two sessions share a name. A pull with nothing new to name calls nothing, and
//! answers the open turn, or the name the next pull opens, with nothing shown. A turn whose first pull is 45 minutes old or more, its
//! margin under the specification's hour, is attended, as an act, before a new one opens. The
//! session's file keeps the open turn's name, its first pull, and what its pulls named and showed.

use std::num::NonZeroU32;

use serde_json::{Map, Value, json};
use wire::{
    Act, ActName, AgentSeat, Effect, Leaf, MadeAs, Path, Pull, Read, Reason, Refusal, Seen, Signal,
    Signalled, Text, Thing,
};

use super::act::{Through, acted, called, through, token};
use super::acts::{RELAYED, WORLDLY};
use super::file::{Change, Session};
use super::reads::task_word;
use super::{Stopped, made, ran};
use crate::bound::ARGUMENT;
use crate::serve::Token;
use crate::{Call, Command, Error, Ran, Tree, World};

/// The leaf's path.
const PATH: &str = "pull";

/// The turn's margin, in seconds: 45 minutes under the specification's hour, past which a turn
/// is attended and a new one opened.
pub const MARGIN: u64 = 45 * 60;

/// The longest a pull runs, in seconds: a read, the takes, the attend at the margin, and the pull.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(45) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the leaf `pull`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new(
            "Pulls new work into the open turn, taking each new task first; or shows a task again.",
        )?,
        Text::new("munus pull [<task>]")?,
        Effect::Act,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(json!({
        "type": "object",
        "properties": {
            "task": {
                "description": "A task the session holds, pulled to show it whole again; with none, new work.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT
            }
        },
        "additionalProperties": false
    }))?;
    leaf.result = serde_json::from_str(wire::SIGNALLED_SCHEMA)?;
    for example in ["munus pull", "munus pull task-1"] {
        leaf.examples.push(Text::new(example)?);
    }
    let refusing = [
        (Reason::Unavailable, "munus pull task-lost"),
        (Reason::NotRunning, "munus pull task-gone"),
        (Reason::InvalidUsage, "munus pull task-1 task-2"),
        (Reason::UnknownOption, "munus pull task-1 --text ready"),
    ];
    let relayed = [
        Reason::NotHeld,
        Reason::TurnEnded,
        Reason::FetchUnnamed,
        Reason::NoSuchTurn,
        Reason::NotCustodian,
        Reason::Unsure,
    ];
    let unprovoked: Vec<Reason> = (WORLDLY.iter().chain(&RELAYED).chain(&relayed))
        .copied()
        .collect();
    Command::listing_unprovoked(leaf, resolve, run, &refusing, &unprovoked)
}

/// Reads at most one word after the path, as the task pulled.
fn resolve(leaf: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    if words.is_empty() {
        return Ok(Map::new());
    }
    task_word(leaf, words)
}

/// Pulls, and gives what the pull kept.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let came = pulled(tree.world(), &args);
    ran(PATH, args, came, Vec::new())
}

/// Pulls as `args` say in `world`, after the turn's margin, and returns what it kept.
fn pulled(world: &World, args: &Map<String, Value>) -> Result<Value, Stopped> {
    let now = world.seconds();
    rolled(world, now)?;
    let Through {
        sessions,
        key,
        session,
    } = through(world)?;
    let token = token(&sessions, &session)?;
    let tasks = match args.get("task").and_then(Value::as_str) {
        Some(task) => vec![task.to_owned()],
        None => taken_new(world, &session, &token)?,
    };
    let name = (session.open.clone())
        .unwrap_or_else(|| format!("{}-{}", session.nonce, session.count + 1));
    if tasks.is_empty() {
        return Ok(json!({ "pull": { "turn": name, "shown": [] } }));
    }
    let pull = Pull::new(
        AgentSeat::new(Text::new(&session.seat)?),
        Text::new(&name)?,
        (tasks.iter().map(|task| Text::new(task))).collect::<Result<_, _>>()?,
    );
    let signalled = called(
        &session.server,
        with(&session, &token, |call| {
            world.plane().signal(call, &Signal::Pull(pull.clone()))
        })?,
    )?;
    let Signalled::Pull(kept) = &signalled else {
        return Err(Stopped::Fault(Error::Plane));
    };
    let shown: Vec<String> = (kept.shown.iter())
        .map(|shown| shown.task.as_str().to_owned())
        .collect();
    sessions.change(key.text.as_str(), world.random(), |found| {
        let Some(mut session) = found else {
            return Ok((Change::Keep, ()));
        };
        if session.open.is_none() {
            session.open = Some(name.clone());
            session.count += 1;
            session.first = Some(now);
        }
        joined(&mut session.named, &tasks);
        joined(&mut session.shown, &shown);
        Ok((Change::Write(Box::new(session)), ()))
    })?;
    serde_json::to_value(&signalled).map_err(|_| Stopped::Fault(Error::Json))
}

/// Adds each of `more` to `list` that it does not hold yet.
fn joined(list: &mut Vec<String>, more: &[String]) {
    for one in more {
        if !list.contains(one) {
            list.push(one.clone());
        }
    }
}

/// Runs `call` with the call `session` makes, `token` read for it.
fn with<T>(
    session: &Session,
    token: &Token,
    call: impl FnOnce(&Call<'_>) -> T,
) -> Result<T, Stopped> {
    let server = session.server.parse().map_err(|_| Error::Session)?;
    Ok(call(&Call {
        server: &server,
        token: token.as_str(),
        principal: &Text::new(&session.principal)?,
        space: &Text::new(&session.space)?,
    }))
}

/// Takes each task waiting at the session's seat that it has not taken yet, each through its
/// retry kept first, and returns those it took. A task another took first is passed over; a take
/// whose answer was lost stops the pull, its retry kept, as its `unsure` says.
fn taken_new(world: &World, session: &Session, token: &Token) -> Result<Vec<String>, Stopped> {
    let seat = Text::new(&session.seat)?;
    let read = Read::new(MadeAs::Seat(seat.clone()), Thing::Seat(seat));
    let seen = called(
        &session.server,
        with(session, token, |call| world.plane().read(call, &read))?,
    )?;
    let Seen::Seat(counted) = seen else {
        return Ok(Vec::new());
    };
    let mut took = Vec::new();
    for task in counted.waiting.iter().map(Text::as_str) {
        if session.taken.iter().any(|kept| kept == task) {
            continue;
        }
        let args = Map::from_iter([("task".to_owned(), Value::from(task))]);
        match acted(world, "take", &args, made::take) {
            Ok(_) => {}
            Err(Stopped::Refused(refusal)) if !stops(&refusal) => continue,
            Err(stopped) => return Err(stopped),
        }
        through(world)?
            .sessions
            .change(&session.key, world.random(), |found| {
                let Some(mut kept) = found else {
                    return Ok((Change::Keep, ()));
                };
                joined(&mut kept.taken, &[task.to_owned()]);
                Ok((Change::Write(Box::new(kept)), ()))
            })?;
        took.push(task.to_owned());
    }
    Ok(took)
}

/// Returns whether a take refused as `refusal` stops the pull: one whose answer was lost, or that
/// reached no server, or no session; a task another holds is passed over.
fn stops(refusal: &Refusal) -> bool {
    !matches!(
        refusal.reason(),
        wire::Open::Known(Reason::NotCustodian | Reason::NotHolder | Reason::IdConflict)
    )
}

/// Attends the open turn where its first pull is [`MARGIN`] old or more at `now`, and closes it
/// in the session's file, so that the pull opens a new one. A turn the plane says has ended is
/// closed alike.
fn rolled(world: &World, now: u64) -> Result<(), Stopped> {
    let Through {
        sessions,
        key,
        session,
    } = through(world)?;
    let (Some(open), Some(first)) = (session.open.clone(), session.first) else {
        return Ok(());
    };
    if now.saturating_sub(first) < MARGIN {
        return Ok(());
    }
    let args = Map::from_iter([("turn".to_owned(), Value::from(open))]);
    match acted(world, "attend", &args, attend) {
        Ok(_) => {}
        Err(Stopped::Refused(refusal))
            if matches!(
                refusal.reason(),
                wire::Open::Known(Reason::TurnEnded | Reason::NoSuchTurn)
            ) => {}
        Err(stopped) => return Err(stopped),
    }
    sessions.change(key.text.as_str(), world.random(), |found| {
        let Some(mut session) = found else {
            return Ok((Change::Keep, ()));
        };
        session.open = None;
        session.first = None;
        session.named.clear();
        session.shown.clear();
        Ok((Change::Write(Box::new(session)), ()))
    })
}

/// Makes an `attend` of the turn `args` name: the turn it ends alone.
fn attend(
    session: &Session,
    args: &Map<String, Value>,
    id: Text,
    _: &World,
) -> Result<Act, Stopped> {
    let mut act = Act::new(id, ActName::Attend, MadeAs::Seat(Text::new(&session.seat)?));
    act.declared = args.get("turn").cloned().into_iter().collect();
    Ok(act)
}
