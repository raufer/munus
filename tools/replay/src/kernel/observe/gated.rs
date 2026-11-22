// SPDX-License-Identifier: Apache-2.0
//! A gated act in the kit's words: what its entry states it waits for (§5), and its read, its state,
//! when it expires and the set it waits after.

use kernel::shape::act::{Ending, Gated, Waits};
use serde_json::{Value, json};

/// What a gated act waits for, as its entry's `waits` writes it (§5): `approval`, or `[approval,
/// <principals>]` where its gate names its witnesses; `[judged, <clause>]`; `{set: <id>}`; or
/// `apply`.
pub fn waits(waits: &Waits) -> Value {
    match waits {
        Waits::Approval(witnesses) if witnesses.is_empty() => json!("approval"),
        Waits::Approval(witnesses) => json!([
            "approval",
            witnesses
                .iter()
                .map(|witness| witness.0.0.clone())
                .collect::<Vec<_>>()
        ]),
        Waits::Judged(clause) => json!(["judged", clause.0]),
        Waits::Set(set) => json!({"set": set.0}),
        Waits::Apply => json!("apply"),
    }
}

/// A gated act's read (§13): its state, `waiting`, `passed`, `expired` or, for any other end
/// without a pass, `ended`; when it expires, or would have; and the set it waits after, where it
/// waits on one.
pub fn read(gated: &Gated) -> Value {
    let (state, expires, waits) = match gated {
        Gated::Waiting(waiting) => ("waiting", waiting.expires, &waiting.waits),
        Gated::Passed(passed) => ("passed", passed.expires, &passed.waits),
        Gated::Ended(ended) => (
            match ended.ending {
                Ending::Expired => "expired",
                Ending::CapacityGone | Ending::Refused(_) | Ending::Revoke | Ending::Stop => {
                    "ended"
                }
            },
            ended.expires,
            &ended.waits,
        ),
    };
    let after = match waits {
        Waits::Set(set) => json!(set.0),
        Waits::Approval(_) | Waits::Judged(_) | Waits::Apply => Value::Null,
    };
    json!({"state": state, "expires": expires.0, "after": after})
}

#[cfg(test)]
mod tests;
