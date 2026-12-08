// SPDX-License-Identifier: Apache-2.0
//! A space as the driver makes it: its owner, and the lines of §6.7 in force, the
//! specification's defaults overlaid by a vector's settings. The lines a send or an ask meets at
//! admission are the grammar's clauses, each reading its line at its bound with the grammar's
//! effect, which the driver gives the kernel when it asks for the rules that may match; a line
//! set to `null` is no clause at all, and a line by the clock is given with its piece. Neither is a
//! fold of verdicts: they are where the space starts. An owner's lines are no part of where a
//! space starts: the space's state holds them, and `Kernel::rules` gives both.

use kernel::rules::guards::{self, Guard};
use kernel::shape::ledger::{Name, Space};
use kernel::shape::parties::Principal;
use kernel::shape::rules::{Bound, Clause, Effect, Layer, Line, Modal, Reads, RolloutState, Scope};
use serde_json::{Map, Value};

use crate::driver::Built;
use crate::kernel::spell::line::bound;

/// The one space a vector is replayed in.
pub const SPACE: &str = "kit";

/// The principal the kit names as the scope's owner, named when the space is made.
pub const OWNER: &str = "owner";

/// The name of the charter's clause that gates a send whose step states a `gate`.
pub const GATE: &str = "gate";

/// Each line of §6.7 by the name the kit's settings give it, with its default; `null` where the
/// default is no line.
const DEFAULTS: [(&str, &str); 19] = [
    ("rate", "[30, 3600]"),
    ("burst", "[10, 60]"),
    ("limit for a pair", "[20, 86400]"),
    ("hops", "4"),
    ("unattended", "20"),
    ("gated", "100"),
    ("share", "0.5"),
    ("selections", "10000"),
    ("showings", "3"),
    ("releases", "12"),
    ("turns", "3600"),
    ("taken, not fetched", "86400"),
    ("wakes", "12"),
    ("fold", "900"),
    ("wakes share", "0.5"),
    ("repeats", "86400"),
    ("task deadline", "1209600"),
    ("attribute", "null"),
    ("spend on wakes", "null"),
];

/// The settings the driver takes only at their defaults, and gives the kernel as no clause: the
/// deadline a task has where nothing states one, the line of showings and the line of releases,
/// which the kernel holds as its own (§4.2, §4.4, §6.7); and the attribute the guards count by
/// (§6.7).
const HELD: [&str; 4] = ["task deadline", "showings", "releases", "attribute"];

/// Where a space starts: its owner and the lines in force, each by its name and value.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    /// The space.
    pub space: Space,
    /// Its owner.
    pub owner: Principal,
    /// Each line in force, by its name, with its value.
    pub lines: Vec<(String, Value)>,
    /// Each line in force that admission reads, at its bound: the send's guards in admission's
    /// order, then the line on a selection's size.
    pub standing: Vec<(Guard, Bound)>,
}

impl Start {
    /// Returns where a space starts under `settings`: the defaults overlaid by them.
    ///
    /// A setting that the kit does not name, a deadline a task has where nothing states one
    /// other than fourteen days, a line of showings or of releases other than its default, an
    /// attribute the guards count by, and a line admission reads whose value has another shape
    /// than its guard's are not built.
    #[must_use]
    pub fn new(settings: &Map<String, Value>) -> Built<Self> {
        let mut lines = Vec::new();
        for (name, default) in DEFAULTS {
            let fallback: Value = serde_json::from_str(default).unwrap_or(Value::Null);
            let value = settings
                .get(name)
                .cloned()
                .unwrap_or_else(|| fallback.clone());
            if HELD.contains(&name) && value != fallback {
                return Built::NotBuilt(format!("new: the setting `{name}`"));
            }
            if !value.is_null() && !HELD.contains(&name) {
                lines.push((name.to_owned(), value));
            }
        }
        if let Some(name) = settings
            .keys()
            .find(|name| !DEFAULTS.iter().any(|(known, _)| known == *name))
        {
            return Built::NotBuilt(format!("new: the setting `{name}`"));
        }
        let mut standing = Vec::new();
        for guard in guards::read() {
            if let Some((_, value)) = lines.iter().find(|(name, _)| name == guard.name()) {
                match bound(guard, value) {
                    Built::Answered(bound) => standing.push((guard, bound)),
                    Built::NotBuilt(what) => return Built::NotBuilt(what),
                }
            }
        }
        Built::Answered(Self {
            space: Space(Name(SPACE.to_owned())),
            owner: Principal(Name(OWNER.to_owned())),
            lines,
            standing,
        })
    }

    /// Returns each line in force that admission reads as a clause of the grammar, named for its
    /// guard, in the space: it reads the line at its bound, with the grammar's effect.
    #[must_use]
    pub fn clauses(&self) -> Vec<Clause> {
        self.standing
            .iter()
            .map(|(guard, bound)| Clause {
                name: Name(guard.name().to_owned()),
                scope: Scope::Space(self.space.clone()),
                layer: Layer::Grammar,
                modal: Modal::MustNot,
                rollout: RolloutState::Enforce,
                reads: Reads::Line(Line {
                    bound: bound.clone(),
                }),
                effect: guards::effect(*guard).unwrap_or(Effect::Refuse),
            })
            .collect()
    }
}
