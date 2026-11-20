// SPDX-License-Identifier: Apache-2.0
//! The graph of a crate's modules, and its cycles. Each use goes to the
//! deepest module its path names, through any `pub use` that names a module
//! again. A use between a module and one that holds it, or that it holds,
//! is no edge: a parent and its child are one unit. Any other use is lifted
//! to the two modules under one parent that hold its ends, so that the
//! modules beside each other under every parent are judged as one graph,
//! and a cycle is two or more of them that each reach the others.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::map::modules::tree::{Crate, Module};

/// Holds one edge between two modules under one parent, and the first use
/// that makes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    /// The module that uses.
    pub from: Module,
    /// The module used.
    pub to: Module,
    /// The file of the use, from the repository's root.
    pub file: String,
    /// Its line.
    pub line: u32,
}

/// Returns the module that `path`, written in `from`, names: the deepest it
/// reaches; none for a path that leaves the crate.
#[must_use]
pub fn resolve(read: &Crate, from: &Module, path: &[String]) -> Option<Module> {
    resolve_within(read, from, path, 0)
}

fn resolve_within(read: &Crate, from: &Module, path: &[String], depth: u8) -> Option<Module> {
    if depth > 8 {
        return None;
    }
    let (mut current, rest): (Module, &[String]) = match path.first()?.as_str() {
        "crate" => (Vec::new(), path.get(1..)?),
        "super" => {
            let up = path.iter().take_while(|part| *part == "super").count();
            let mut module = from.clone();
            for _ in 0..up {
                module.pop()?;
            }
            (module, path.get(up..)?)
        }
        "self" => (from.clone(), path.get(1..)?),
        first => {
            if read.modules.contains_key(&child(from, first)) {
                (from.clone(), path)
            } else {
                let alias = read.aliases.get(&(from.clone(), first.to_owned()))?;
                let target = resolve_within(read, from, alias, depth + 1)?;
                (target, path.get(1..)?)
            }
        }
    };
    for part in rest {
        let next = child(&current, part);
        if read.modules.contains_key(&next) {
            current = next;
        } else if let Some(alias) = read.aliases.get(&(current.clone(), part.clone())) {
            match resolve_within(read, &current, alias, depth + 1) {
                Some(target) => current = target,
                None => break,
            }
        } else {
            break;
        }
    }
    Some(current)
}

fn child(module: &Module, name: &str) -> Module {
    module.iter().cloned().chain([name.to_owned()]).collect()
}

/// Returns every edge between two modules under one parent, each with the
/// first use that makes it.
#[must_use]
pub fn edges(read: &Crate) -> Vec<Edge> {
    let mut found: BTreeMap<(Module, Module), (String, u32)> = BTreeMap::new();
    for used in &read.uses {
        if read.tests.iter().any(|test| used.from.starts_with(test)) {
            continue;
        }
        let Some(to) = resolve(read, &used.from, &used.path) else {
            continue;
        };
        let from = &used.from;
        if from.starts_with(&to) || to.starts_with(from) {
            continue;
        }
        let shared = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
        let (Some(a), Some(b)) = (from.get(..=shared), to.get(..=shared)) else {
            continue;
        };
        let witness = (used.file.clone(), used.line);
        found
            .entry((a.to_vec(), b.to_vec()))
            .and_modify(|first| *first = first.clone().min(witness.clone()))
            .or_insert(witness);
    }
    found
        .into_iter()
        .map(|((from, to), (file, line))| Edge {
            from,
            to,
            file,
            line,
        })
        .collect()
}

/// Returns each cycle among the edges: for each set of modules under one
/// parent that each reach the others, the shortest circle from the first of
/// them, as its edges in order.
#[must_use]
pub fn cycles(edges: &[Edge]) -> Vec<Vec<Edge>> {
    let mut next: BTreeMap<&Module, Vec<&Edge>> = BTreeMap::new();
    for edge in edges {
        next.entry(&edge.from).or_default().push(edge);
    }
    let reach = |start: &Module| -> BTreeSet<Module> {
        let mut seen = BTreeSet::new();
        let mut pending = vec![start.clone()];
        while let Some(module) = pending.pop() {
            for edge in next.get(&module).into_iter().flatten() {
                if seen.insert(edge.to.clone()) {
                    pending.push(edge.to.clone());
                }
            }
        }
        seen
    };
    let nodes: BTreeSet<&Module> = edges.iter().map(|edge| &edge.from).collect();
    let mut judged: BTreeSet<Module> = BTreeSet::new();
    let mut found = Vec::new();
    for node in nodes {
        if judged.contains(node) {
            continue;
        }
        let ahead = reach(node);
        if !ahead.contains(node) {
            continue;
        }
        let set: BTreeSet<Module> = ahead
            .iter()
            .filter(|other| reach(other).contains(node))
            .cloned()
            .collect();
        judged.extend(set.iter().cloned());
        found.extend(circle(node, &set, &next));
    }
    found
}

/// The shortest circle from `start` back to it, through `set` alone.
fn circle(
    start: &Module,
    set: &BTreeSet<Module>,
    next: &BTreeMap<&Module, Vec<&Edge>>,
) -> Option<Vec<Edge>> {
    let mut came: BTreeMap<Module, &Edge> = BTreeMap::new();
    let mut pending = VecDeque::from([start.clone()]);
    while let Some(module) = pending.pop_front() {
        for edge in next.get(&module).into_iter().flatten() {
            if !set.contains(&edge.to) || came.contains_key(&edge.to) {
                continue;
            }
            came.insert(edge.to.clone(), edge);
            if &edge.to == start {
                let mut path = vec![(*edge).clone()];
                let mut at = edge.from.clone();
                while &at != start {
                    let back = came.get(&at)?;
                    path.push((*back).clone());
                    at = back.from.clone();
                }
                path.reverse();
                return Some(path);
            }
            pending.push_back(edge.to.clone());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{cycles, edges};
    use crate::map::modules::tree::{Crate, Use};

    fn module(path: &str) -> Vec<String> {
        path.split("::")
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect()
    }

    fn crate_with(modules: &[&str], uses: &[(&str, &str, u32)]) -> Crate {
        Crate {
            modules: modules
                .iter()
                .map(|name| (module(name), format!("{name}.rs")))
                .collect(),
            aliases: [((Vec::new(), "again".to_owned()), module("a"))]
                .into_iter()
                .collect(),
            tests: [module("c::tests")].into_iter().collect(),
            uses: uses
                .iter()
                .map(|(from, path, line)| Use {
                    from: module(from),
                    path: path.split("::").map(str::to_owned).collect(),
                    file: format!("{from}.rs"),
                    line: *line,
                })
                .collect(),
        }
    }

    /// Each cycle of the crate, each edge as `from -> to at line`.
    fn found(read: &Crate) -> Vec<Vec<String>> {
        cycles(&edges(read))
            .iter()
            .map(|cycle| {
                cycle
                    .iter()
                    .map(|edge| {
                        format!(
                            "{} -> {} at {}",
                            edge.from.join("::"),
                            edge.to.join("::"),
                            edge.line
                        )
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn two_modules_that_use_each_other_are_a_cycle_and_a_parent_with_its_child_is_not() {
        let read = crate_with(
            &["", "a", "a::x", "b", "c", "c::d"],
            &[
                ("a::x", "crate::b::Thing", 3),
                ("b", "crate::again::Item", 7),
                ("c", "self::d::Item", 2),
                ("c::d", "super::Item", 4),
                ("b", "std::fmt", 9),
            ],
        );

        assert_eq!(found(&read), [["a -> b at 3", "b -> a at 7"]]);
    }

    #[test]
    fn a_circle_of_three_is_named_from_its_first_module_in_order() {
        let read = crate_with(
            &["", "a", "b", "c"],
            &[
                ("a", "crate::b", 1),
                ("b", "super::c", 2),
                ("c", "crate::a::X", 3),
            ],
        );

        assert_eq!(
            found(&read),
            [["a -> b at 1", "b -> c at 2", "c -> a at 3"]]
        );
    }

    #[test]
    fn uses_in_one_direction_are_no_cycle_and_a_test_s_use_is_none_of_them() {
        let read = crate_with(
            &["", "a", "b", "c", "c::tests"],
            &[
                ("a", "crate::b", 1),
                ("b", "crate::c", 2),
                ("a", "crate::c", 3),
                ("c::tests", "crate::a", 4),
            ],
        );

        assert_eq!(found(&read), Vec::<Vec<String>>::new());
    }
}
