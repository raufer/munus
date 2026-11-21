// SPDX-License-Identifier: Apache-2.0
//! A signal of the kit, dispatched by its name.

use serde_json::{Map, Value, json};

use super::step;
use crate::driver::{Built, Driver};
use crate::kernel::KernelDriver;

/// Returns what the signal's arm makes of `given` over a fresh space: the words of what is not
/// built, or of a fault, `answered` where it is answered, and none where the step is no signal's.
fn taken(given: &Value) -> Option<String> {
    let Ok(Built::Answered(space)) = KernelDriver.new(&Map::new()) else {
        panic!("no space");
    };
    let given = given.as_object().cloned().unwrap_or_default();
    step(&space, &given).map(|taken| match taken {
        Ok(Built::NotBuilt(what)) => what,
        Ok(Built::Answered(_)) => "answered".to_owned(),
        Err(fault) => fault.0,
    })
}

/// Each signal of the kit stops as not built in its own words, and a step that is no signal is
/// left to the driver's other arms.
///
/// Scenario: a fresh space given each of the five signals of §1.3 and one the kit does not name,
/// each by `bo` about `@hold1`, and a step of time (§1.3).
///
/// Expected behavior:
/// - each signal is not built, in the words `signal <its name>`;
/// - the step of time is no signal's.
#[test]
fn each_signal_is_dispatched_by_its_name_and_a_step_that_is_none_is_left() {
    for name in ["heartbeat", "progress", "cursor", "pull", "wait", "nudge"] {
        let signal = json!({"do": "signal", "signal": name, "by": "bo", "hold": "@hold1"});
        assert_eq!(taken(&signal), Some(format!("signal {name}")), "{name}");
    }
    assert_eq!(taken(&json!({"do": "time", "advance": 5})), None);
}

/// A step of a signal that names none is no signal of the kit, and is not built in words that say
/// so.
///
/// Scenario: a fresh space given a signal by `bo` about `@hold1` that names no signal, and one
/// whose name is a number (§1.3).
///
/// Expected behavior:
/// - each is not built, in the words of a signal that names none.
#[test]
fn a_signal_that_names_none_is_not_built() {
    for signal in [
        json!({"do": "signal", "by": "bo", "hold": "@hold1"}),
        json!({"do": "signal", "signal": 7, "by": "bo", "hold": "@hold1"}),
    ] {
        assert_eq!(taken(&signal), Some(super::NAMELESS.to_owned()), "{signal}");
    }
}
