// SPDX-License-Identifier: Apache-2.0
//! A `rule` that declares `limit` in the kernel's words: each line it names, by its name in §6.7,
//! at its bound, which `line::bound` spells as it does a setting the space starts under. A name
//! that is no line of §6.7 is given to the kernel unread, which refuses it `undeclared` (§8.1). A
//! value of another shape than its line's, and a line no admission reads (one by the clock, or the
//! spend on wakes), stop the act as not built: the text has no code for the first, and the
//! second's reaction is not built.
//!
//! The model's list of lines holds one name §6.7 does not, `task deadline`. A limit whose first
//! name of no line is `task deadline`, or is nearest to it in the model's list, would be admitted,
//! or refused with other nearest names, by the model, where the kernel refuses it `undeclared`
//! with §6.7's names alone; it stops as not built until the two lists agree, so that no vector
//! reads as a wrong answer.

use kernel::acts::Stated;
use kernel::acts::rule::{Limited, Rule};
use kernel::admit::nearest::nearest;
use kernel::rules::guards::{self, Guard};
use kernel::shape::ledger::Name;
use kernel::shape::rules::Line;
use serde_json::{Map, Value};

use super::beyond;
use super::line::bound;
use crate::driver::Built;

/// Returns the limit `step` states: each line it names, in the order named.
///
/// # Errors
///
/// The words of what is not built: a field past `declares` and `lines`; `lines` that is no
/// object; a line no admission reads; a value of another shape than its line's; a first name of
/// no line of §6.7 that is the model's `task deadline` or nearest to it.
pub fn limit(step: &Map<String, Value>) -> Result<Stated, String> {
    beyond(step, &["declares", "lines"])?;
    let lines = step
        .get("lines")
        .and_then(Value::as_object)
        .ok_or_else(|| "a limit whose `lines` is no object".to_owned())?;
    let mut limited = Vec::new();
    for (name, value) in lines {
        let Some(guard) = Guard::named(name) else {
            let first = !limited
                .iter()
                .any(|line| matches!(line, Limited::Unread(_)));
            if first && the_model_s_own(name) {
                return Err(format!(
                    "the line `{name}`, which the model's list holds as `{DEADLINE}` and §6.7 does not"
                ));
            }
            limited.push(Limited::Unread(Name(name.clone())));
            continue;
        };
        if guards::shape(guard).is_none() {
            return Err(format!("the line `{name}`, which no admission reads"));
        }
        match bound(guard, value) {
            Built::Answered(bound) => limited.push(Limited::Line {
                name: Name(name.clone()),
                line: Line { bound },
            }),
            Built::NotBuilt(_) => return Err(format!("the line `{name}` at `{value}`")),
        }
    }
    Ok(Stated::Rule(Rule::Limit { lines: limited }))
}

/// The line the model's list holds that §6.7 does not.
const DEADLINE: &str = "task deadline";

/// Returns whether `name`, no line of §6.7, is the model's `task deadline` or among its nearest
/// names in the model's list, §6.7's lines and `task deadline`.
fn the_model_s_own(name: &str) -> bool {
    let listed: Vec<Name> = guards::names()
        .chain([DEADLINE])
        .map(|line| Name(line.to_owned()))
        .collect();
    name == DEADLINE
        || nearest(&Name(name.to_owned()), &listed)
            .iter()
            .any(|near| near.0 == DEADLINE)
}

#[cfg(test)]
mod tests;
