// SPDX-License-Identifier: Apache-2.0
//! A session of an agent at its seat: its file in the state directory (`file`), the key it is
//! found at (`key`), and the leaves `register`, which takes the seat and writes the file, and
//! `session`, which reads it alone. Both run in their tree's [`crate::World`].
//!
//! A leaf never prints the token, and never puts it in the environment: it reads it at each call
//! from the data directory the session names.

mod file;
mod key;
mod register;
mod show;

pub use file::{NAMED_MAX, STATE_DIR, Session, Sessions, holds, state_directory};
pub use key::{KEY, KEY_LONGEST, Key, Origin, SESSION, key, own, worktree};
pub(crate) use register::command as register;
pub(crate) use show::command as show;

use wire::{Outcome, Refusal};

use crate::{Error, Ran};

/// Why a leaf of a session stopped short of its result: a refusal, which it answers, or a fault
/// of the program, which the outermost writer answers.
#[derive(Debug)]
pub enum Stopped {
    /// The leaf refuses, as this refusal says.
    Refused(Box<Refusal>),
    /// The program met a fault of its own.
    Fault(Error),
}

impl From<Error> for Stopped {
    fn from(fault: Error) -> Self {
        Self::Fault(fault)
    }
}

impl From<wire::Error> for Stopped {
    fn from(fault: wire::Error) -> Self {
        Self::Fault(Error::from(fault))
    }
}

/// Returns what the leaf at `path` ran to with `args`: its result, with `next` as what may follow;
/// or its refusal, with its arguments and the leaf's help as what may follow; or the fault that
/// stopped it.
pub(crate) fn ran(
    path: &str,
    args: serde_json::Map<String, serde_json::Value>,
    came: Result<serde_json::Value, Stopped>,
    next: Vec<wire::NextAction>,
) -> Ran {
    match came {
        Ok(result) => Ok((Outcome::Result { args, result }, next)),
        Err(Stopped::Refused(refusal)) => crate::answer::helped(path, Some(args), *refusal),
        Err(Stopped::Fault(fault)) => Err(fault),
    }
}
