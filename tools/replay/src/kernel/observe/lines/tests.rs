// SPDX-License-Identifier: Apache-2.0
//! The lines a limit states, written as the kit writes them.

use kernel::shape::ledger::{Name, Time};
use kernel::shape::rules::{Bound, Line, Share};
use serde_json::json;

use super::written;

/// The line `name` at `bound`.
fn line(name: &str, bound: Bound) -> (Name, Line) {
    (Name(name.to_owned()), Line { bound })
}

/// A share of `parts` of `of`.
fn share(parts: u64, of: u64) -> Bound {
    Bound::Share(Share::new(parts, of).expect("a share"))
}

/// A limit's lines are written as an object in the order named, each value in the shape the kit
/// gives its line, a share as the number it reads as.
///
/// Scenario: the lines `share` at 1 of 2, `gated` at a count of 4, `rate` at 1 per 3,600 seconds
/// and `repeats` at a length of 10, in that order; and shares of 1 of 1, 0 of 1, 1 of 4 and
/// 1 of 3 (§6.7).
///
/// Expected behavior:
/// - the object holds `share` 0.5, `gated` 4, `rate` `[1, 3600]` and `repeats` 10, in that order;
/// - 1 of 1 is the integer 1 and 0 of 1 the integer 0, 1 of 4 is 0.25, and 1 of 3, which has no
///   decimal spelling, is written as none.
#[test]
fn a_limit_s_lines_are_written_in_order_in_the_kit_s_shape_of_each_value() {
    let lines = [
        line("share", share(1, 2)),
        line("gated", Bound::Count(4)),
        line(
            "rate",
            Bound::PerWindow {
                count: 1,
                window: Time(3_600),
            },
        ),
        line("repeats", Bound::Length(Time(10))),
    ];
    let one = |bound: Bound| written(&[line("share", bound)])["share"].clone();

    let text = written(&lines).to_string();

    assert_eq!(
        text,
        r#"{"share":0.5,"gated":4,"rate":[1,3600],"repeats":10}"#
    );
    assert_eq!(
        (
            one(share(1, 1)),
            one(share(0, 1)),
            one(share(1, 4)),
            one(share(1, 3))
        ),
        (json!(1), json!(0), json!(0.25), json!(null))
    );
}
