// SPDX-License-Identifier: Apache-2.0
//! The window a read of a measure over live facts holds a fact to, without a store.

use kernel::shape::ledger::{Time, Window};

use super::within;

/// A fact counts in a window as the reference model counts it, at both edges and after the time
/// of the read.
///
/// Scenario: a fact began to count at 10; it is held to rolling windows of 11, 10, 1 and 0 and
/// to fixed windows, read at 20, at 10 and at 9 (§1.4, §6.7).
///
/// Expected behavior:
/// - read at 20, a rolling window of 11 holds it and one of 10 does not;
/// - read at 10, a rolling window of 1 holds it and one of 0 does not;
/// - read at 9, before it began, a rolling window of 1 holds it, as the model counts it;
/// - a fixed window from 10 to 11 holds it, one from 11 and one up to 10 do not, read at 20 or 9.
#[test]
fn a_fact_counts_in_a_window_as_the_reference_model_counts_it() {
    let rolling = |length| Window::Rolling(Time(length));
    let fixed = |from, to| Window::Fixed {
        from: Time(from),
        to: Time(to),
    };
    let held = [
        (rolling(11), 20),
        (rolling(10), 20),
        (rolling(1), 10),
        (rolling(0), 10),
        (rolling(1), 9),
        (fixed(10, 11), 20),
        (fixed(10, 11), 9),
        (fixed(11, 20), 20),
        (fixed(0, 10), 9),
    ]
    .map(|(window, now)| within(window, Time(now), Time(10)));

    assert_eq!(
        held,
        [true, false, true, false, true, true, true, false, false]
    );
}
