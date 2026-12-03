// SPDX-License-Identifier: Apache-2.0
//! Where a tool's examples and benches name a crate that its map lists for
//! its tests alone. Cargo gives an example or a bench every dependency of the
//! tests, so the manifest cannot keep such a crate from them; `MAP-002`
//! refuses one that a program names ([`judge`](crate::map::judge)).
//!
//! A program reaches a crate only by naming it: in a `use`, in a path of its
//! code, or in `extern crate`. The reader reads each file of the program from
//! its root down, as the module lint does ([`tree`]), and finds the crate's
//! name, as the code spells it, among the words of its code; comments and
//! strings are no code. A name of the program's own that is spelled as the
//! crate is found too: rename it. What a macro writes is not read: only the
//! compiler expands it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::map::modules::tokens::{Token, tokens};
use crate::map::modules::tree;
use crate::map::place::Place;
use crate::map::table::Table;
use crate::map::workspace::{Member, Section};
use crate::system::System;

/// Holds where a program first names a crate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mention {
    /// The program, as a reader names it, such as ``example `serve` ``.
    pub program: String,
    /// The file, from the root.
    pub file: String,
    /// The line.
    pub line: u32,
}

/// The name that a member's code gives a dependency declared at `key`.
#[must_use]
pub fn spelled(key: &str) -> String {
    key.replace('-', "_")
}

/// Returns, for each dependency of the tests of `member` that its examples
/// and benches name, by the name its code gives it, where they first do. A
/// member that is no tool, or a tool whose map lists nothing for its tests
/// alone, is not read.
#[must_use]
pub fn named(
    table: &Table,
    member: &Member,
    place: &Place,
    root: &Path,
    system: &dyn System,
) -> BTreeMap<String, Mention> {
    let Place::Tool(tool) = place else {
        return BTreeMap::new();
    };
    if table
        .tools
        .iter()
        .find(|known| &known.name == tool)
        .is_none_or(|known| known.tests_may_import.is_empty())
    {
        return BTreeMap::new();
    }
    let names: BTreeSet<String> = member
        .dependencies
        .iter()
        .filter(|dependency| dependency.section == Section::Tests)
        .map(|dependency| spelled(&dependency.key))
        .collect();
    let mut found = BTreeMap::new();
    for program in &member.examples_and_benches {
        let read = tree::read(&program.file, root, system);
        let files: BTreeSet<&String> = read.modules.values().collect();
        for file in files {
            let Ok(text) = system.read(&root.join(file)) else {
                continue;
            };
            for located in tokens(&text) {
                if let Token::Word(word) = located.token
                    && names.contains(&word)
                {
                    found.entry(word).or_insert_with(|| Mention {
                        program: program.named.clone(),
                        file: file.clone(),
                        line: located.line,
                    });
                }
            }
        }
    }
    found
}
