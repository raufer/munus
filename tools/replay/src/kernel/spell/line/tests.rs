// SPDX-License-Identifier: Apache-2.0
//! The kit's value of a line in the kernel's words.

use kernel::rules::guards::Guard;
use kernel::shape::ledger::Time;
use kernel::shape::rules::{Bound, Share};
use serde_json::{Value, json};

use super::bound;
use crate::driver::Built;

/// The bound a value spells, or the words it is not built in.
fn spelled(guard: Guard, value: &Value) -> Result<Bound, String> {
    match bound(guard, value) {
        Built::Answered(bound) => Ok(bound),
        Built::NotBuilt(what) => Err(what),
    }
}

/// A share of `parts` of `of`.
fn share(parts: u64, of: u64) -> Bound {
    Bound::Share(Share::new(parts, of).unwrap())
}

/// Each of the eight lines a send or an ask meets is spelled at its default by the shape of its
/// guard's value, and a value of another shape is not built.
///
/// Scenario: the kit's defaults for hops, repeats, the rate, the burst, the limit for a pair, the
/// unattended cap, the gated cap and the share (§6.7); then hops at `[4, 60]`, the rate at `30`, and
/// repeats at `"a day"`.
///
/// Expected behavior:
/// - hops is a count of 4, the unattended cap one of 20 and the gated cap one of 100;
/// - repeats is a length of 86,400 seconds;
/// - the rate is 30 in 3,600 seconds, the burst 10 in 60 and the limit for a pair 20 in 86,400;
/// - the share is 1 of 2;
/// - each value of another shape is not built, naming its setting.
#[test]
fn each_line_a_send_meets_is_spelled_by_the_shape_of_its_guard_s_value() {
    let per = |count, seconds| Bound::PerWindow {
        count,
        window: Time(seconds),
    };
    let defaults = [
        (Guard::Hops, json!(4), Bound::Count(4)),
        (Guard::Repeats, json!(86_400), Bound::Length(Time(86_400))),
        (Guard::Rate, json!([30, 3_600]), per(30, 3_600)),
        (Guard::Burst, json!([10, 60]), per(10, 60)),
        (Guard::Pair, json!([20, 86_400]), per(20, 86_400)),
        (Guard::Unattended, json!(20), Bound::Count(20)),
        (Guard::Gated, json!(100), Bound::Count(100)),
        (Guard::Share, json!(0.5), share(1, 2)),
    ];
    for (guard, value, expected) in defaults {
        assert_eq!(spelled(guard, &value), Ok(expected), "{guard:?}");
    }
    let wrong = [
        (Guard::Hops, json!([4, 60]), "hops"),
        (Guard::Rate, json!(30), "rate"),
        (Guard::Repeats, json!("a day"), "repeats"),
    ];
    for (guard, value, named) in wrong {
        assert_eq!(
            spelled(guard, &value),
            Err(format!("new: the setting `{named}`")),
            "{guard:?}"
        );
    }
}

/// A share is read exactly from the number the kit gives, through its shortest decimal spelling,
/// to at most nineteen digits after the point, and never past 1.
///
/// Scenario: the share at 0.25, at 1, at 0.5 against 50 of 100, at 0.0000000000000000001 (one of
/// ten to the nineteenth), at 0.00000000000000000001 (twenty digits after the point), at 1.5 and at
/// -0.5 (§6.7).
///
/// Expected behavior:
/// - 0.25 is 1 of 4, and 1 is 1 of 1;
/// - 0.5 is the share 50 of 100 is, in its reduced form;
/// - the nineteen-digit share is 1 of ten to the nineteenth;
/// - the twenty-digit share, 1.5 and -0.5 are each not built.
#[test]
fn a_share_is_read_exactly_to_nineteen_digits_and_never_past_one() {
    let refused = Err("new: the setting `share`".to_owned());

    assert_eq!(spelled(Guard::Share, &json!(0.25)), Ok(share(1, 4)));
    assert_eq!(spelled(Guard::Share, &json!(1)), Ok(share(1, 1)));
    assert_eq!(spelled(Guard::Share, &json!(0.5)), Ok(share(50, 100)));
    assert_eq!(
        spelled(Guard::Share, &json!(0.000_000_000_000_000_000_1)),
        Ok(share(1, 10_000_000_000_000_000_000))
    );
    assert_eq!(
        spelled(Guard::Share, &json!(0.000_000_000_000_000_000_01)),
        refused
    );
    assert_eq!(spelled(Guard::Share, &json!(1.5)), refused);
    assert_eq!(spelled(Guard::Share, &json!(-0.5)), refused);
}
