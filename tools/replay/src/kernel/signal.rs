// SPDX-License-Identifier: Apache-2.0
//! A signal of the kit (§1.3), dispatched by its name, one arm for each: what the kernel's decider
//! of that signal hears is folded as a verdict is (`ledger::heard`). A signal whose decider the
//! kernel has not built is not built, in the step's own words, and so is a step of a signal that
//! names none, which the kit's form gives no meaning.

use serde_json::{Map, Value};

use kernel::admit::beat::Beat;
use kernel::ledger;
use kernel::seats::beat::Heartbeat;
use kernel::shape::ledger::Id;
use kernel::shape::parties::Credential;

use crate::driver::{Built, Fault, Observation};
use crate::kernel::Kernel;
use crate::kernel::answer::Handed;
use crate::kernel::{converse, observe};

/// The words of a step of a signal that names none.
pub const NAMELESS: &str = "signal: a signal that names none";

/// Takes a signal, `{"do": "signal", "signal": <name>, …}`; none for any other step. A fault is
/// a decider's whose answers do not fit together.
#[must_use]
pub fn step(
    space: &Kernel,
    step: &Map<String, Value>,
) -> Option<Result<Built<(Kernel, Observation)>, Fault>> {
    if step.get("do").and_then(Value::as_str) != Some("signal") {
        return None;
    }
    let Some(name) = step.get("signal").and_then(Value::as_str) else {
        return Some(Ok(Built::NotBuilt(NAMELESS.to_owned())));
    };
    Some(Ok(match name {
        "heartbeat" => return Some(heartbeat(space, step)),
        "progress" => Built::NotBuilt("signal progress".to_owned()),
        "cursor" => Built::NotBuilt("signal cursor".to_owned()),
        "pull" => Built::NotBuilt("signal pull".to_owned()),
        "wait" => Built::NotBuilt("signal wait".to_owned()),
        other => Built::NotBuilt(format!("signal {other}")),
    }))
}

/// Takes a heartbeat, `{"by", "hold"}`: the kernel's decider of a heartbeat hears it, and what it
/// decided is folded into the state as a verdict is.
///
/// # Errors
///
/// A [`Fault`] where the kernel's answers do not fit together.
fn heartbeat(
    space: &Kernel,
    step: &Map<String, Value>,
) -> Result<Built<(Kernel, Observation)>, Fault> {
    let field = |key: &str| step.get(key).and_then(Value::as_str).map(str::to_owned);
    let (Some(by), Some(hold)) = (field("by"), field("hold")) else {
        return Ok(Built::NotBuilt(
            "signal heartbeat: a heartbeat that names no principal or hold".to_owned(),
        ));
    };
    let heartbeat = Heartbeat {
        credential: Credential(by),
        hold: Id(hold),
    };
    let mut handed = Handed::new();
    let heard = match converse::<Beat>(&heartbeat, space, &mut handed)? {
        Built::Answered(heard) => heard,
        Built::NotBuilt(what) => return Ok(Built::NotBuilt(format!("signal heartbeat: {what}"))),
    };
    let observed = observe::heard(&heard)?;
    let mut space = space.clone();
    space.state = ledger::heard(space.state, &heard);
    Ok(Built::Answered((space, observed)))
}

#[cfg(test)]
mod tests;
