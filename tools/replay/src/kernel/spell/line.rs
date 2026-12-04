// SPDX-License-Identifier: Apache-2.0
//! The kit's value of a line of §6.7 in the kernel's words: its bound, by the shape of the guard's
//! value. One function spells it, for the settings a space starts under.

use kernel::rules::guards::{self, Guard, Shape};
use kernel::shape::ledger::Time;
use kernel::shape::rules::{Bound, Share};
use serde_json::Value;

use crate::driver::Built;

/// Returns the bound of `guard`'s line at the kit's `value`, by the shape of the guard's value
/// (§6.7): a count from an integer; a count over a window from a pair `[count, seconds]`; a length
/// from an integer of seconds; a share from a number, read exactly through its shortest
/// round-trip decimal spelling.
///
/// A value of another shape, and a guard that no admission reads, are not built, in words that
/// name the setting.
#[must_use]
pub fn bound(guard: Guard, value: &Value) -> Built<Bound> {
    let read = guards::shape(guard).and_then(|shape| match shape {
        Shape::Count => count(value).map(Bound::Count),
        Shape::PerWindow => match value.as_array().map(Vec::as_slice) {
            Some([count_of, seconds]) => Some(Bound::PerWindow {
                count: count(count_of)?,
                window: Time(seconds.as_u64()?),
            }),
            _ => None,
        },
        Shape::Length => value.as_u64().map(|seconds| Bound::Length(Time(seconds))),
        Shape::Share => share(value).map(Bound::Share),
    });
    read.map_or_else(
        || Built::NotBuilt(format!("new: the setting `{}`", guard.name())),
        Built::Answered,
    )
}

/// Returns a count from an integer that fits one.
fn count(value: &Value) -> Option<u32> {
    value.as_u64().and_then(|count| u32::try_from(count).ok())
}

/// Returns a share from a number: an integer, or a number spelled the shortest way that reads
/// back as the same value, which never writes an exponent; none past 1 or below 0.
fn share(value: &Value) -> Option<Share> {
    let spelled = match (value.as_u64(), value.as_f64()) {
        (Some(whole), _) => whole.to_string(),
        (None, Some(number)) if value.is_f64() => format!("{number}"),
        (None, Some(_) | None) => return None,
    };
    Share::decimal(&spelled)
}

#[cfg(test)]
mod tests;
