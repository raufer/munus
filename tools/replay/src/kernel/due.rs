// SPDX-License-Identifier: Apache-2.0
//! A step of time. The clock moves on, and nothing else: what falls due on the facts an act names
//! is the kernel's to record on the act's way (§8.1, step 4), and every other fact, and every read,
//! is read as it stands; what falls due with no act is the courier's (§8.2).

use kernel::shape::ledger::Time;
use serde_json::{Map, Value};

use crate::driver::{Built, Observation};
use crate::kernel::Kernel;

/// Takes a step of time, `{"do": "time", "advance": n}`: the clock moves on by `n` seconds, and
/// nothing else; none for any other step.
#[must_use]
pub fn time(space: &Kernel, step: &Map<String, Value>) -> Option<Built<(Kernel, Observation)>> {
    if step.get("do").and_then(Value::as_str) != Some("time") {
        return None;
    }
    let Some(advance) = step.get("advance").and_then(Value::as_u64) else {
        return Some(Built::NotBuilt(
            "time: an advance that is no whole number of seconds".to_owned(),
        ));
    };
    let mut space = space.clone();
    space.now = Time(space.now.0.saturating_add(advance));
    Some(Built::Answered((
        space,
        Observation {
            outcome: "ok".to_owned(),
            refusal: None,
            receipt: None,
            entries: Vec::new(),
        },
    )))
}

#[cfg(test)]
mod tests;
