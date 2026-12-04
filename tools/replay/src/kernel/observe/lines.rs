// SPDX-License-Identifier: Apache-2.0
//! The lines a limit states, as the kit writes them in its `declared`: an object of each line's
//! name and value, in the order named (§6.7).

use kernel::shape::ledger::Name;
use kernel::shape::rules::{Bound, Line, Share};
use serde_json::{Value, json};

/// Returns the lines `lines` as the kit writes them: each line's value under its name, in order.
pub fn written(lines: &[(Name, Line)]) -> Value {
    Value::Object(
        lines
            .iter()
            .map(|(name, line)| (name.0.clone(), bound(&line.bound)))
            .collect(),
    )
}

/// A line's bound as the kit writes a line's value (§6.7): a count, a pair `[count, seconds]`, a
/// length in seconds, and a share as the number it reads as (`share`).
fn bound(bound: &Bound) -> Value {
    match bound {
        Bound::Count(count) => json!(count),
        Bound::PerWindow { count, window } => json!([count, window.0]),
        Bound::Length(length) => json!(length.0),
        Bound::Share(share) => self::share(*share),
    }
}

/// A share as the kit writes it: a whole, 0 of 1 or 1 of 1, as an integer; any other share as the
/// number its exact decimal spelling reads as. A share read from the kit is a decimal, so its `of`
/// divides a power of ten of at most 19 digits, and its spelling reads back as the number it was
/// read from; a share whose `of` divides no such power has no decimal spelling, and is written as
/// none.
fn share(share: Share) -> Value {
    let (parts, of) = (share.parts(), share.of());
    if of == 1 {
        return json!(parts);
    }
    (1..=19_u32)
        .find_map(|digits| {
            let ten = 10_u128.pow(digits);
            (ten % u128::from(of) == 0).then(|| {
                let scaled = u128::from(parts) * (ten / u128::from(of));
                format!("0.{scaled:0>width$}", width = digits as usize)
            })
        })
        .and_then(|text| text.parse::<f64>().ok())
        .and_then(serde_json::Number::from_f64)
        .map_or(Value::Null, Value::Number)
}

#[cfg(test)]
mod tests;
