// SPDX-License-Identifier: Apache-2.0
//! State (§1): a space as the fold of the verdicts committed into it, and what applies one.
//!
//! A verdict holds everything that was decided: the entries, each fact at its new value, what
//! is served to each head. So [`apply`] takes no clock, no answer and no rule to look up, and
//! returns no error: a verdict that was decided always applies, as a replay applies outcomes
//! and never decides again (§9, clause 10). The state is a value: the kernel keeps nothing
//! between calls, and whoever holds a state passes it.

pub mod state;

pub use state::{State, apply};
