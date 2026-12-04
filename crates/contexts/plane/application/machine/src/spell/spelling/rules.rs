// SPDX-License-Identifier: Apache-2.0
//! The spelling of each type of the kernel's `shape::rules` that an entry or a fact of a spelled
//! kind holds: a scope and an epoch, and a clause, which a limit puts, with the line it reads.

use kernel::shape::rules;

cases!(rules::Scope { Installation(first), Space(first), Compartment(first), Enactment(first) });
fields!(rules::Epoch { scope, number });
one!(rules::Installation);
fields!(rules::Compartment { space, name });
fields!(rules::Enactment {
    space,
    protocol,
    key
});
fields!(rules::Clause {
    name,
    scope,
    layer,
    modal,
    rollout,
    reads,
    effect
});
cases!(rules::Layer {
    Grammar,
    Charter,
    Conventions,
    Commitments
});
cases!(rules::Modal {
    Must,
    MustNot,
    May,
    Can
});
cases!(rules::RolloutState {
    Off,
    Log,
    Warn,
    Freeze,
    Enforce
});
cases!(rules::Reads { Nothing, Line(first) });
fields!(rules::Line { bound });
cases!(rules::Bound {
    Count(first),
    PerWindow { count, window },
    Length(first),
    Share(first)
});
cases!(rules::Effect { Refuse, Gate(first) });
cases!(rules::Gate { Approval(first), Cap });

/// A share as a pair of its parts and its whole, `[parts, of]`, read back through `Share::new`, so
/// that only a share in its reduced form reads: one value, one spelling.
impl super::Spelling for rules::Share {
    fn put(&self) -> ::serde_json::Value {
        super::Spelling::put(&(self.parts(), self.of()))
    }

    fn get(value: &::serde_json::Value) -> Result<Self, super::Unread> {
        let (parts, of): (u64, u64) = super::Spelling::get(value)?;
        rules::Share::new(parts, of)
            .filter(|share| (share.parts(), share.of()) == (parts, of))
            .ok_or_else(|| super::Unread(format!("the share {parts} of {of}, in no reduced form")))
    }
}
