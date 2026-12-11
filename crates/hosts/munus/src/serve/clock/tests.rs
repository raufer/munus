// SPDX-License-Identifier: Apache-2.0
//! Whether a kept time is ahead of the system's clock by more than the lead its skew is allowed.

use kernel::shape::ledger::Time;

use super::{LEAD, ahead};

/// A kept time is ahead of the system's clock only past the lead allowed for its skew, ten
/// seconds, an interval of the follower's.
///
/// Scenario: the system's clock at 1,000; what varies is the time kept: 990, behind it; 1,000,
/// at it; 1,010, ahead by the lead; 1,011, a second past it; and the furthest a store holds,
/// with the system's clock at its own furthest too.
///
/// Expected behavior:
/// - the lead is 10 seconds;
/// - only 1,011 is ahead, and the furthest is not ahead of the furthest.
#[test]
fn a_kept_time_is_ahead_only_past_the_lead_allowed_for_skew() {
    let now = 1_000;

    let each = [990, 1_000, 1_010, 1_011].map(|kept| ahead(Time(kept), now));
    let furthest = ahead(Time(u64::MAX >> 1), u64::MAX);

    assert_eq!(LEAD, 10);
    assert_eq!(each, [false, false, false, true]);
    assert!(!furthest);
}
