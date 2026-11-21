// SPDX-License-Identifier: Apache-2.0
//! `MAP-011`: inside every crate but the kernel, modules depend in one
//! direction. The lint reads each crate's library and programs from their
//! root files ([`tree`]), with no outside tool, and finds each knot of
//! modules under one parent: two or more that each reach the others
//! ([`graph`]). Each line that holds a use inside a knot is one finding,
//! which names what it uses, the way back, and every module of the knot; so
//! a row of `known.toml` admits the one line it records, and a module that
//! joins a knot, or a use added inside one, is a finding of its own. A
//! parent and its child are one unit, and no knot. A module under
//! `#[cfg(test)]` is a test's, and its uses are none. The kernel is left
//! out: its sections and deciders are held by their own rule.
//!
//! What the reader does not read, each for its reason:
//! - what a macro writes, a derive's, an attribute's or a function-like
//!   macro's: it is not in the source, and only the compiler expands it.
//!   The paths written in a `macro_rules!` body are read where it is
//!   written, as its module's uses;
//! - a module that a macro declares, for the same reason;
//! - a path through `extern crate self as <name>`: no crate of the workspace
//!   declares one;
//! - a `#[cfg]` other than `#[cfg(test)]` on a module: the module is read as
//!   built, since a knot in any one build is a knot.
//!
//! A `#[cfg(test)]` on an item that is no module, such as a `use` or a
//! function, leaves its uses the crate's: only a module is a test's.
//!
//! A crate's root files are where Cargo looks for them unless a manifest
//! says otherwise: `src/lib.rs`, `src/main.rs` and each file of `src/bin/`.
//! No crate of the workspace places them elsewhere.

pub mod graph;
pub mod syntax;
#[cfg(test)]
mod tests;
pub mod tokens;
pub mod tree;

use std::collections::BTreeMap;

use crate::context::Context;
use crate::finding::lints::House;
use crate::finding::{Finding, relative};
use crate::map::workspace::word;
use crate::system::System;

/// The lint's id.
pub const LINT: House = House::Map011;

/// The crate the lint leaves out, by its word.
pub const EXCEPTED: &str = "kernel";

/// Returns a finding for each line that lies on a knot of modules, in each
/// crate of the workspace but the kernel; a file that two roots read is
/// judged once.
#[must_use]
pub fn findings(context: &Context, system: &dyn System) -> Vec<Finding> {
    let mut found = BTreeMap::new();
    for package in &context.packages {
        let name = word(&package.name);
        if name == EXCEPTED {
            continue;
        }
        let folder = package.manifest.trim_end_matches("Cargo.toml");
        let programs = system.list(&context.root.join(folder).join("src/bin"));
        let roots = [
            format!("{folder}src/lib.rs"),
            format!("{folder}src/main.rs"),
        ]
        .into_iter()
        .chain(
            programs
                .iter()
                .filter(|file| file.extension().is_some_and(|extension| extension == "rs"))
                .map(|file| relative(&file.to_string_lossy(), &context.root)),
        );
        for root_file in roots {
            let read = tree::read(&root_file, &context.root, system);
            for on in graph::on_knots(&graph::edges(&read)) {
                found
                    .entry((on.file.clone(), on.line))
                    .or_insert_with(|| finding(name, &on));
            }
        }
    }
    found.into_values().collect()
}

/// The finding of one line on a knot: what it uses, the way back, and every
/// module of the knot.
fn finding(word: &str, on: &graph::OnKnot) -> Finding {
    let name = |module: &[String]| format!("`{}`", module.join("::"));
    let used: Vec<String> = on.to.iter().map(|module| name(module)).collect();
    let back: Vec<String> = on
        .back
        .iter()
        .map(|edge| {
            let (file, line) = edge.at.first().cloned().unwrap_or_default();
            format!(
                "{} uses {} at line {line} of `{file}`",
                name(&edge.from),
                name(&edge.to)
            )
        })
        .collect();
    let knot: Vec<String> = on.knot.iter().map(|module| name(module)).collect();
    let first = used.first().cloned().unwrap_or_default();
    let whole = match knot.as_slice() {
        [a, b] => format!(
            "{a} and {b} of `{word}` use each other, so neither can be read or changed without the other"
        ),
        _ => format!(
            "{} of `{word}` each reach the others, so none of them can be read or changed without the others",
            joined(&knot)
        ),
    };
    let message = format!(
        "{} uses {} here, and {first} leads back to it ({}): {whole}",
        name(&on.from),
        joined(&used),
        back.join(", then "),
    );
    Finding::new(
        LINT,
        &on.file,
        on.line,
        &message,
        "Move what the modules need of each other into one of them, or into a module beside them that uses neither, so that their uses run one way",
    )
}

/// Words joined as a sentence joins them: `a`, `b` and `c`.
fn joined(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
