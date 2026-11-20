// SPDX-License-Identifier: Apache-2.0
//! `MAP-011`: inside every crate but the kernel, modules depend in one
//! direction. The lint reads each crate's library and programs from their
//! root files ([`tree`]), with no outside tool, and finds each set of modules
//! under one parent that use one another in a circle ([`graph`]). A parent
//! and its child are one unit, and no cycle. The kernel is left out: its
//! sections and deciders are held by their own rule.
//!
//! A crate's root files are where Cargo looks for them unless a manifest
//! says otherwise: `src/lib.rs`, `src/main.rs` and each file of `src/bin/`.
//! No crate of the workspace places them elsewhere.

pub mod graph;
pub mod syntax;
pub mod tokens;
pub mod tree;

use crate::context::Context;
use crate::finding::{Finding, relative};
use crate::map::workspace::word;
use crate::system::System;

/// The lint's id.
pub const LINT: &str = "MAP-011";

/// The crate the lint leaves out, by its word.
pub const EXCEPTED: &str = "kernel";

/// Returns a finding for each cycle of modules in each crate of the
/// workspace but the kernel.
#[must_use]
pub fn findings(context: &Context, system: &dyn System) -> Vec<Finding> {
    let mut found = Vec::new();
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
            found.extend(
                graph::cycles(&graph::edges(&read))
                    .iter()
                    .filter_map(|cycle| finding(name, cycle)),
            );
        }
    }
    found
}

/// The finding of one cycle, placed at its first use.
fn finding(word: &str, cycle: &[graph::Edge]) -> Option<Finding> {
    let first = cycle.first()?;
    let name = |module: &[String]| format!("`{}`", module.join("::"));
    let names: Vec<String> = cycle.iter().map(|edge| name(&edge.from)).collect();
    let steps: Vec<String> = cycle
        .iter()
        .map(|edge| {
            format!(
                "{} uses {} at line {} of `{}`",
                name(&edge.from),
                name(&edge.to),
                edge.line,
                edge.file
            )
        })
        .collect();
    let message = match (names.as_slice(), steps.as_slice()) {
        ([a, b], [there, back]) => format!(
            "The modules {a} and {b} of `{word}` use each other: {there}, and {back}, so neither can be read or changed without the other"
        ),
        _ => format!(
            "The modules {} of `{word}` use one another in a circle: {}, so none of them can be read or changed without the others",
            joined(&names),
            joined(&steps)
        ),
    };
    Some(Finding::new(
        LINT,
        &first.file,
        first.line,
        &message,
        "Move what the modules need of each other into one of them, or into a module beside them that uses neither, so that their uses run one way",
    ))
}

/// Words joined as a sentence joins them: `a`, `b` and `c`.
fn joined(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
