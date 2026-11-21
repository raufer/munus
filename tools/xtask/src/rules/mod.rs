// SPDX-License-Identifier: Apache-2.0
//! The stages that hold, in `verify` itself, what of the ten rules neither
//! the compiler nor Clippy can hold: every crate inherits the
//! workspace's lints ([`inherit`]), the sizes of files and folders
//! ([`size`]), the structural rules that ast-grep runs ([`structural`]), each
//! test's docstring, which the structural stage reads ([`docstring`]) and
//! judges by its form ([`form`]) over its blocks ([`commonmark`]), what
//! would change what ast-grep reads ([`parser`]), and each test's time
//! allowance ([`time`]).
//!
//! The compiler, Clippy and rustdoc hold the rest of what this repository
//! holds today, from `[workspace.lints]` of the root `Cargo.toml` and the
//! thresholds and lists of `clippy.toml`. Each stage here, as each lint
//! there, ships with cases that must fail.

pub mod commonmark;
pub mod docstring;
pub mod form;
pub mod inherit;
pub mod parser;
pub mod size;
pub mod structural;
pub mod time;

use crate::affected::{self, Scope};
use crate::context::Context;
use crate::stage::Stage;

/// Returns the stages of this module, in the order their notes are shown.
/// The time allowance is no stage of its own: the test stage applies it to
/// the report it reads.
#[must_use]
pub fn standard() -> Vec<Box<dyn Stage>> {
    vec![
        Box::new(inherit::Inheritance),
        Box::new(size::Sizes),
        Box::new(structural::Structural),
    ]
}

/// Returns the folder of each crate that the change affects, from the root,
/// in the order of the workspace's members.
#[must_use]
pub fn crate_folders(context: &Context) -> Vec<String> {
    let chosen: Vec<String> = match affected::scope(context) {
        Scope::Nothing => Vec::new(),
        Scope::Workspace => context
            .packages
            .iter()
            .map(|package| package.name.clone())
            .collect(),
        Scope::Crates(crates) => crates.into_iter().map(|found| found.package).collect(),
    };
    context
        .packages
        .iter()
        .filter(|package| chosen.contains(&package.name))
        .map(|package| {
            package
                .manifest
                .trim_end_matches("Cargo.toml")
                .trim_end_matches('/')
                .to_owned()
        })
        .collect()
}
