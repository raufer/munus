// SPDX-License-Identifier: Apache-2.0
//! When a gated act expires (§5): at the time its author stated as its expiry, or else at the
//! deadline its author stated for what it would open, or else 24 hours after its admission. An
//! expiry is a time, and is reached at its instant (§6.2), so an approval at that instant finds the
//! act expired.

use crate::shape::act::Waiting;
use crate::shape::ledger::Time;

/// How long after its admission a gated act expires where its author stated neither an expiry nor
/// a deadline for what it would open: 24 hours (§5).
pub const AFTER: Time = Time(24 * 60 * 60);

/// Returns when a gated act admitted at `admitted` expires: at `stated`, the time its author stated
/// as its expiry; or else at `deadline`, the deadline its author stated for what it would open; or
/// else [`AFTER`] its admission (§5).
#[must_use]
pub fn expires(stated: Option<Time>, deadline: Option<Time>, admitted: Time) -> Time {
    stated
        .or(deadline)
        .unwrap_or(Time(admitted.0.saturating_add(AFTER.0)))
}

/// Returns the expiry of a gated act that still waits, where it has come by `now`, the instant
/// itself included (§5, §6.2), so that its end falls due; none where it is still to come.
#[must_use]
pub fn come(waiting: &Waiting, now: Time) -> Option<Time> {
    (waiting.expires <= now).then_some(waiting.expires)
}
