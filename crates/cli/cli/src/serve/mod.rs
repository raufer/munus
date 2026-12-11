// SPDX-License-Identifier: Apache-2.0
//! The leaf `serve`: a development server's start, checked, with its token,
//! and the events that the server's log is made of.
//!
//! In development, a server listens on `127.0.0.1` alone: no option names
//! another address, so [`LOOPBACK`] is the only one a start can hold, and a
//! line that tries to name one is refused by the reader as an option the leaf
//! does not take. It serves one space, which `--space` names once; a second
//! `--space` is refused as a form the leaf does not take. The port is 7117
//! unless `--port` gives another, and `0` lets the system choose one. The
//! clock is the system's, or, with `--clock held`, one that only a call moves,
//! which development alone allows, and development is the only mode there is.
//!
//! The leaf's run reads the start from what the line gives and makes its
//! development token ([`Token`]): with `--data`, a directory of
//! up to [`DIRECTORY`] characters, the token kept in that directory,
//! made and kept there whole with the mode `0600` when it has none, and
//! reused only from a directory and a file that the start's user owns and
//! whose modes let no other user change them, nor read the file
//! ([`Token::kept`]); with nothing kept otherwise. Its result is the start, [`Serve`], the value a
//! serving program is handed; serving it is not built, so the program prints
//! the start as the leaf's result, like any other. A server's log is a run of
//! [`Event`]s, one line each, which [`log`](crate::log) writes in the line's
//! form; their names are one list, [`Event::NAMES`].

mod data;
mod event;
mod files;
mod look;
mod start;
mod token;

use std::num::NonZeroU32;

pub use data::FILE;
pub use event::{Event, Failure, Ready, Why};
pub use files::{Files, SystemFiles};
use serde_json::{Map, Value, json};
pub use start::{Clock, LOOPBACK, PORT, Serve, Storage};
pub use token::Token;
use wire::{Effect, Leaf, Outcome, Path, Reason, Refusal, Text};

use crate::bound::{ARGUMENT, DIRECTORY};
use crate::command::Ran;
use crate::{Command, Error, Tree};

/// The leaf's path.
pub(crate) const PATH: &str = "serve";

/// The longest that a start takes, in seconds: it reads its line and keeps a token.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(5) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the leaf `serve`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new(
            "Checks a development server's start, on this machine's loopback address alone, and makes its token, kept with `--data`; serving it is not built.",
        )?,
        Text::new(
            "munus serve [--data <data>] [--port <port>] [--clock <clock>] [--space <space>] [--owner <owner>]",
        )?,
        Effect::Read,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(parameters())?;
    leaf.result = serde_json::from_value(start::result())?;
    for example in [
        "munus serve",
        "munus serve --port 0 --clock held --space kit --owner owner",
    ] {
        leaf.examples.push(Text::new(example)?);
    }
    let refusing = [
        (Reason::UnknownOption, "munus serve --host 0.0.0.0"),
        (Reason::InvalidValue, "munus serve --port 65536"),
        (Reason::InvalidUsage, "munus serve --space dev --space eng"),
    ]
    .map(|(reason, line)| (reason, line.to_owned()));
    Command::listing(leaf, resolve, run, &refusing)
}

/// Returns the schema of the leaf's options: each optional, with its default.
fn parameters() -> Value {
    json!({
        "type": "object",
        "properties": {
            "data": {
                "description": "A directory that keeps the token, made when it is missing; with none, nothing is kept.",
                "type": "string",
                "minLength": 1,
                "maxLength": DIRECTORY
            },
            "port": {
                "description": "The port on `127.0.0.1`, the one address served; `0` lets the system choose one.",
                "type": "integer",
                "minimum": 0,
                "maximum": u16::MAX,
                "default": PORT
            },
            "clock": {
                "description": "The system's clock, or `held`: one that only a call moves, which development alone allows.",
                "type": "string",
                "enum": Clock::NAMES,
                "default": Clock::System.name()
            },
            "space": {
                "description": "The one space served.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT,
                "default": start::SPACE
            },
            "owner": {
                "description": "The principal who owns the space.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT,
                "default": start::OWNER
            }
        },
        "additionalProperties": false
    })
}

/// Takes no word but its options: any other word is a form the leaf does not take.
fn resolve(leaf: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    if words.is_empty() {
        Ok(Map::new())
    } else {
        Err(Box::new(Refusal::invalid_usage(&leaf.template)))
    }
}

/// Reads the start from `args`, with its token made, or kept where it is stored, and gives it as the result.
fn run(_: &Tree, args: Map<String, Value>) -> Ran {
    let serve = Serve::read(&args, |storage| match storage {
        Storage::Memory => Token::made(),
        Storage::Directory(directory) => Token::kept(directory),
    })?;
    let result = json!({ "serve": serve.value() });
    Ok((Outcome::Result { args, result }, Vec::new()))
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::{command, resolve};

    /// The leaf takes no word but its options.
    ///
    /// Scenario: the leaf `serve` reading two sets of words after its path, its options
    /// already taken out by the reader: none, and the one word `now`.
    ///
    /// Expected behavior:
    /// - no words give no arguments;
    /// - `now` is refused with details that hold the template alone, asserted whole.
    #[test]
    fn the_leaf_takes_no_word_but_its_options() {
        let leaf = command().unwrap().leaf().clone();
        assert_eq!(resolve(&leaf, &[]), Ok(Map::new()));
        let mut template = Map::new();
        template.insert(
            "usage".to_owned(),
            json!("munus serve [--data <data>] [--port <port>] [--clock <clock>] [--space <space>] [--owner <owner>]"),
        );
        assert_eq!(
            resolve(&leaf, &["now"]).map_err(|refusal| Value::Object(refusal.details().clone())),
            Err(Value::Object(template))
        );
    }
}
