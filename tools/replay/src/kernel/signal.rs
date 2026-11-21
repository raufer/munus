// SPDX-License-Identifier: Apache-2.0
//! A signal of the kit (§1.3), dispatched by its name, one arm for each: what the kernel's decider
//! of that signal hears is folded as a verdict is (`ledger::heard`). A signal whose decider the
//! kernel has not built is not built, in the step's own words, and so is a step of a signal that
//! names none, which the kit's form gives no meaning.

use serde_json::{Map, Value};

use crate::driver::{Built, Fault, Observation};
use crate::kernel::Kernel;

/// The words of a step of a signal that names none.
pub const NAMELESS: &str = "signal: a signal that names none";

/// Takes a signal, `{"do": "signal", "signal": <name>, …}`; none for any other step. A fault is
/// a decider's whose answers do not fit together.
#[must_use]
pub fn step(
    _space: &Kernel,
    step: &Map<String, Value>,
) -> Option<Result<Built<(Kernel, Observation)>, Fault>> {
    if step.get("do").and_then(Value::as_str) != Some("signal") {
        return None;
    }
    let Some(name) = step.get("signal").and_then(Value::as_str) else {
        return Some(Ok(Built::NotBuilt(NAMELESS.to_owned())));
    };
    Some(Ok(match name {
        "heartbeat" => Built::NotBuilt("signal heartbeat".to_owned()),
        "progress" => Built::NotBuilt("signal progress".to_owned()),
        "cursor" => Built::NotBuilt("signal cursor".to_owned()),
        "pull" => Built::NotBuilt("signal pull".to_owned()),
        "wait" => Built::NotBuilt("signal wait".to_owned()),
        other => Built::NotBuilt(format!("signal {other}")),
    }))
}

#[cfg(test)]
mod tests;
