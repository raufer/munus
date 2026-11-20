// SPDX-License-Identifier: Apache-2.0
//! The kernel: the specification's nouns, and how the kernel is asked and what it asks back.
//!
//! [`shape`] gives each word of the specification's table of words (§12) its one type, the
//! positions of an act, a task, a hold, a turn and a hand as closed sums, and the form in
//! which every decider is written: the questions it asks, the table of answers it is given,
//! and the verdict it returns. No rule is decided here yet.
//!
//! The crate has no dependency, takes no clock, does nothing asynchronous, and builds with no
//! `std`, for a target that has none.
// No `std`: the tests alone, which run on the machine, take its prelude.
#![cfg_attr(not(test), no_std)]
// A position names every field it holds wherever it is taken apart, so that a field added
// later stops the build until each transition says what becomes of it. The lint's case that
// must fail is among the tests of `tools/xtask`.
#![deny(clippy::rest_pattern_accessible_field)]

extern crate alloc;

pub mod shape;
