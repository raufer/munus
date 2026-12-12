// SPDX-License-Identifier: Apache-2.0
//! The leaf `register`: a session's start at its key. It reads the server's token
//! from its data directory, takes the seat `<role>/<key>` in its own name as the principal
//! `<key>` under a new act's id, which starts the registration anew and fences any earlier one at
//! the key (`spec:276`), and writes the session's file, clean: a new turn nonce, no turn named, no
//! unsure act. A second start at the same key so repoints the seat to itself.

use std::num::NonZeroU32;
use std::path::Path as FilePath;

use client::Server;
use serde_json::{Map, Value, json};
use wire::{Act, ActName, Effect, Leaf, MadeAs, NextAction, Path, Reason, Refusal, Text};

use super::file::{Session, Sessions, state_directory};
use super::key::{KEY_LONGEST, Origin, key, worktree};
use super::{Stopped, ran};
use crate::bound::{ARGUMENT, DIRECTORY};
use crate::command::{nonce, options_alone};
use crate::serve::{FILE, PORT, Token};
use crate::{Call, Command, Error, Ran, Tree, Unanswered, World, act_id};

/// The leaf's path.
const PATH: &str = "register";

/// The role whose seat a session takes where the line names none.
const ROLE: &str = "agent";

/// The reasons that only a running server relays, or a lost answer gives, which no line that
/// `cli::run` runs can provoke: the plane's refusals of the take, and an answer lost.
const UNPROVOKED: [Reason; 4] = [
    Reason::NotHolder,
    Reason::BuiltIn,
    Reason::Unauthenticated,
    Reason::Unsure,
];

/// The longest a start's take takes, in seconds: the client's deadline and its answer's.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(45) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the leaf `register`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new(
            "Starts a session: takes the seat `<role>/<key>` at the server whose `--data` it names.",
        )?,
        Text::new(
            "munus register --data <data> [--key <key>] [--role <role>] [--port <port>] [--space <space>]",
        )?,
        Effect::Act,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(parameters())?;
    leaf.result = serde_json::from_value(result())?;
    for example in [
        "munus register --data data",
        "munus register --data data --key bo --role agent --port 7117 --space dev",
    ] {
        leaf.examples.push(Text::new(example)?);
    }
    let refusing = [
        (Reason::TokenUnreadable, "munus register --data nowhere"),
        (Reason::NotRunning, "munus register --data data --port 1"),
        (
            Reason::UnknownOption,
            "munus register --data data --host 0.0.0.0",
        ),
        (Reason::MissingOption, "munus register"),
        (
            Reason::InvalidValue,
            "munus register --data data --port 65536",
        ),
        (Reason::InvalidUsage, "munus register --data data seat"),
    ];
    Command::listing_unprovoked(leaf, options_alone, run, &refusing, &UNPROVOKED)
}

/// Returns the schema of the leaf's options: `--data` required, each other with its default.
fn parameters() -> Value {
    json!({
        "type": "object",
        "properties": {
            "data": {
                "description": "The data directory of the `munus serve` the session calls, whose token each call reads; never the token itself.",
                "type": "string",
                "minLength": 1,
                "maxLength": DIRECTORY
            },
            "key": {
                "description": format!("The key the session is kept at, and its seat's key, at most {KEY_LONGEST} characters: by default `MUNUS_KEY`, else the worktree's name."),
                "type": "string",
                "minLength": 1,
                "maxLength": KEY_LONGEST
            },
            "role": {
                "description": "The role whose seat at the key the session takes.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT,
                "default": ROLE
            },
            "port": {
                "description": "The server's port on `127.0.0.1`.",
                "type": "integer",
                "minimum": 1,
                "maximum": u16::MAX,
                "default": PORT
            },
            "space": {
                "description": "The space the server serves.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT,
                "default": crate::serve::SPACE
            }
        },
        "required": ["data"],
        "additionalProperties": false
    })
}

/// Returns the schema of the leaf's result: the session it started.
fn result() -> Value {
    json!({
        "type": "object",
        "properties": {
            "register": {
                "type": "object",
                "properties": {
                    "key": { "type": "string" },
                    "seat": { "type": "string" },
                    "principal": { "type": "string" },
                    "hold": { "type": "string" },
                    "server": { "type": "string" },
                    "space": { "type": "string" }
                },
                "required": ["key", "seat", "principal", "hold", "server", "space"],
                "additionalProperties": false
            }
        },
        "required": ["register"],
        "additionalProperties": false
    })
}

/// Starts the session that `args` name, and gives it as the result, `munus session` next.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let came = registered(tree.world(), &args);
    let next = vec![NextAction::new(
        Text::new("munus session")?,
        Text::new("Show the session")?,
    )];
    ran(PATH, args, came, next)
}

/// Returns the option `name` of `args` as text, or `default` where it is not given.
fn option<'a>(args: &'a Map<String, Value>, name: &str, default: &'a str) -> &'a str {
    args.get(name).and_then(Value::as_str).unwrap_or(default)
}

/// Starts the session that `args` name in `world`, and returns what the leaf prints of it.
fn registered(world: &World, args: &Map<String, Value>) -> Result<Value, Stopped> {
    let key = key(world, args.get("key").and_then(Value::as_str))?;
    let (role, space) = (
        option(args, "role", ROLE),
        option(args, "space", crate::serve::SPACE),
    );
    let port = args
        .get("port")
        .and_then(Value::as_u64)
        .unwrap_or(u64::from(PORT));
    let data = world.resolved(FilePath::new(option(args, "data", "")));
    let sessions = Sessions::at(&state_directory(world).ok_or(Error::Session)?)?;
    let token_path = data.join(FILE);
    let Some(token) = Token::read_kept(&data, sessions.owner()?) else {
        let path = Text::new(&crate::bound::cut(&token_path.to_string_lossy()))?;
        return Err(Stopped::Refused(Box::new(Refusal::token_unreadable(&path))));
    };
    let server = format!("http://127.0.0.1:{port}");
    let seat = format!("{role}/{}", key.text.as_str());
    let id = act_id(world.random())?;
    let mut act = Act::new(id.clone(), ActName::Take, MadeAs::Seat(Text::new(&seat)?));
    act.declared = vec![json!(seat)];
    let call = Call {
        server: &server.parse::<Server>().map_err(|_| Error::Session)?,
        token: token.as_str(),
        principal: &key.text,
        space: &Text::new(space)?,
    };
    let receipt = match world.plane().act(&call, &act) {
        Ok(receipt) => receipt,
        Err(Unanswered::Refused(refusal)) => return Err(Stopped::Refused(refusal)),
        Err(Unanswered::Unreached) => {
            let refusal = Refusal::not_running(&Text::new(&server)?);
            return Err(Stopped::Refused(Box::new(refusal)));
        }
        Err(Unanswered::Unsure) => return Err(Stopped::Refused(Box::new(Refusal::unsure(&id)))),
        Err(Unanswered::Fault(_)) => return Err(Stopped::Fault(Error::Plane)),
    };
    let hold = receipt
        .opened
        .first()
        .ok_or(Error::Plane)?
        .fact
        .as_str()
        .to_owned();
    let session = Session {
        key: key.text.as_str().to_owned(),
        server: server.clone(),
        space: space.to_owned(),
        data,
        principal: key.text.as_str().to_owned(),
        seat: seat.clone(),
        hold: hold.clone(),
        worktree: match &key.origin {
            Origin::Worktree(path) => Some(path.clone()),
            Origin::Given | Origin::Variable => worktree(world),
        },
        session: (world.variable(super::key::SESSION))
            .filter(|set| !set.is_empty())
            .map(|set| set.to_string_lossy().into_owned()),
        nonce: nonce(world.random())?,
        count: 0,
        unsure: Vec::new(),
    };
    sessions.write(&session, world.random())?;
    Ok(json!({ "register": {
        "key": session.key,
        "seat": seat,
        "principal": session.principal,
        "hold": hold,
        "server": server,
        "space": space,
    }}))
}
