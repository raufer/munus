// SPDX-License-Identifier: Apache-2.0
//! What a read of one group of a measure over live facts holds to a window: the reference
//! model's rule, which every store reads by alike.
//!
//! The model counts a send's repeats where the message was opened, or the waiting send admitted,
//! less than the window before the time of the read (`models/reference/kernel/tasks.py`,
//! `_repeats`: `t["opened"] > w.now - window`), with no bound at the time of the read. That is
//! not the kernel's `ledger::measure::holds`, which holds a row of a measure over a window only up
//! to the time it is read at, so this module says the model's rule once, in the store's own words.

use kernel::shape::ledger::{Time, Window};

/// Returns whether a fact that began to count at `since` counts in `window`, read at `now`, as
/// the reference model counts it: a rolling window holds what began less than its length before
/// `now`, and a fixed one what began from its start and before its end. Neither is bounded at
/// `now`: a fact that began after it counts, as the model counts it.
#[must_use]
pub const fn within(window: Window, now: Time, since: Time) -> bool {
    match window {
        Window::Rolling(length) => since.0.saturating_add(length.0) > now.0,
        Window::Fixed { from, to } => since.0 >= from.0 && since.0 < to.0,
    }
}

#[cfg(test)]
mod tests;
