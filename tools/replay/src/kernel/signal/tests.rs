// SPDX-License-Identifier: Apache-2.0
//! A signal of the kit, dispatched by its name.

use serde_json::{Map, Value, json};

use super::step;
use crate::driver::{Built, Driver};
use crate::kernel::KernelDriver;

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
    let Ok(Built::Answered(space)) = KernelDriver.new(&Map::new()) else {
        panic!("no space");
    };
    let given = |value: Value| value.as_object().cloned().unwrap_or_default();
    for name in ["heartbeat", "progress", "cursor", "pull", "wait", "nudge"] {
        let signal = given(json!({"do": "signal", "signal": name, "by": "bo", "hold": "@hold1"}));
        let taken = step(&space, &signal).map(|taken| match taken {
            Ok(Built::NotBuilt(what)) => what,
            Ok(Built::Answered(_)) => "answered".to_owned(),
            Err(fault) => fault.0,
        });
        assert_eq!(taken, Some(format!("signal {name}")), "{name}");
    }
    let time = given(json!({"do": "time", "advance": 5}));
    assert!(step(&space, &time).is_none());
}
