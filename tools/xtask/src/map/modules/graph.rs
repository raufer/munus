// SPDX-License-Identifier: Apache-2.0
//! The graph of a crate's modules, and its knots. Each use goes to the
//! deepest module its path names, through the names that each module's
//! `use`s, items and globs give. A use between a module and one that holds
//! it, or that it holds, is no edge: a parent and its child are one unit.
//! Any other use is lifted to the two modules under one parent that hold its
//! ends, so that the modules beside each other under every parent are judged
//! as one graph. A knot is two or more of them that each reach the others;
//! every use that makes an edge inside a knot lies on a circle, and each
//! line that holds one is a finding of its own.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::map::modules::tree::{Crate, Module, Use, Written};

/// Holds one edge between two modules under one parent, and each use that
/// makes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    /// The module that uses.
    pub from: Module,
    /// The module used.
    pub to: Module,
    /// Each file and line of a use that makes it, sorted; the first is the
    /// first use.
    pub at: Vec<(String, u32)>,
}

/// Holds one line that makes an edge inside a knot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnKnot {
    /// The file, from the repository's root.
    pub file: String,
    /// The line.
    pub line: u32,
    /// The module that uses, under the knot's parent.
    pub from: Module,
    /// The modules of the knot that the line uses.
    pub to: Vec<Module>,
    /// The shortest way back from the first of them to `from`, each step
    /// at its first use.
    pub back: Vec<Edge>,
    /// Every module of the knot, sorted.
    pub knot: Vec<Module>,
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
        "self" | "super" => {
            let mut module = from.clone();
            let mut taken = 0;
            for part in path
                .iter()
                .take_while(|part| *part == "self" || *part == "super")
            {
                if part == "super" {
                    module.pop()?;
                }
                taken += 1;
            }
            (module, path.get(taken..)?)
        }
        first => (
            name_in(read, from, first, depth, Seen::Within)?,
            path.get(1..)?,
        ),
    };
    for part in rest {
        match name_in(read, &current, part, depth + 1, seen(from, &current)) {
            Some(next) if next != current => current = next,
            Some(_) | None => break,
        }
    }
    Some(current)
}

/// Names where a module's names are looked at from: inside it or a module
/// it holds, where a private `use` is seen too, or outside, where only what
/// a `pub use` gives is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    /// From the module itself or one it holds.
    Within,
    /// From any other module.
    Outside,
}

/// How `module`'s names are seen from `from`.
fn seen(from: &Module, module: &Module) -> Seen {
    if from.starts_with(module) {
        Seen::Within
    } else {
        Seen::Outside
    }
}

/// The module that `name`, in `module`, lands in: a child module; the module
/// itself for an item of its own; where its `use` names; or where a glob of
/// it brings the name from. Seen from outside, only a `pub use` and a
/// `pub use` glob bring a name on.
fn name_in(read: &Crate, module: &Module, name: &str, depth: u8, from: Seen) -> Option<Module> {
    if depth > 8 {
        return None;
    }
    let child = child(module, name);
    if read.modules.contains_key(&child) {
        return Some(child);
    }
    if read.items.contains(&(module.clone(), name.to_owned())) {
        return Some(module.clone());
    }
    let key = (module.clone(), name.to_owned());
    if let Some(path) = read.aliases.get(&key)
        && (from == Seen::Within || read.exported.contains(&key))
    {
        return resolve_within(read, module, path, depth + 1);
    }
    globbed(read, module, name, depth, from).map(|(_, found)| found)
}

/// The module whose glob, in `module`, brings `name`, and where the name
/// lands; seen from outside, a `pub use` glob alone.
fn globbed(
    read: &Crate,
    module: &Module,
    name: &str,
    depth: u8,
    from: Seen,
) -> Option<(Module, Module)> {
    read.globs
        .get(module)
        .into_iter()
        .flatten()
        .filter(|(_, public)| from == Seen::Within || *public)
        .find_map(|(glob, _)| {
            let target = resolve_within(read, module, glob, depth + 1)?;
            if &target == module {
                return None;
            }
            name_in(read, &target, name, depth + 1, seen(module, &target))
                .map(|found| (target, found))
        })
}

fn child(module: &Module, name: &str) -> Module {
    module.iter().cloned().chain([name.to_owned()]).collect()
}

/// The module that a use names where it is written, or none. A path in the
/// code whose first name its own module gives, by a child, an item or a
/// `use`, names nothing more than that `use` did; one whose first name a
/// glob brings names a module where it goes past the glob's module, which
/// the glob already names.
fn named(read: &Crate, used: &Use) -> Option<Module> {
    let first = used.path.first()?;
    if used.written == Written::Use || matches!(first.as_str(), "crate" | "self" | "super") {
        return resolve(read, &used.from, &used.path);
    }
    let own = (used.from.clone(), first.clone());
    if read.modules.contains_key(&child(&used.from, first))
        || read.items.contains(&own)
        || read.aliases.contains_key(&own)
    {
        return None;
    }
    let (target, _) = globbed(read, &used.from, first, 0, Seen::Within)?;
    let to = resolve(read, &used.from, &used.path)?;
    (to != target).then_some(to)
}

/// Returns every edge between two modules under one parent, each with every
/// use that makes it.
#[must_use]
pub fn edges(read: &Crate) -> Vec<Edge> {
    let mut found: BTreeMap<(Module, Module), BTreeSet<(String, u32)>> = BTreeMap::new();
    for used in &read.uses {
        if read.tests.iter().any(|test| used.from.starts_with(test)) {
            continue;
        }
        let Some(to) = named(read, used) else {
            continue;
        };
        let from = &used.from;
        let shared = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
        // A module and one that holds it share all of the shorter path, so
        // one of the two has no module under the shared parent: no edge.
        let (Some(a), Some(b)) = (from.get(..=shared), to.get(..=shared)) else {
            continue;
        };
        found
            .entry((a.to_vec(), b.to_vec()))
            .or_default()
            .insert((used.file.clone(), used.line));
    }
    found
        .into_iter()
        .map(|((from, to), at)| Edge {
            from,
            to,
            at: at.into_iter().collect(),
        })
        .collect()
}

/// Each module's edges out.
fn following(edges: &[Edge]) -> BTreeMap<&Module, Vec<&Edge>> {
    let mut next: BTreeMap<&Module, Vec<&Edge>> = BTreeMap::new();
    for edge in edges {
        next.entry(&edge.from).or_default().push(edge);
    }
    next
}

/// Returns each knot among the edges: a set of two or more modules under
/// one parent that each reach the others, sorted, the knots in the order of
/// their first modules.
#[must_use]
pub fn knots(edges: &[Edge]) -> Vec<Vec<Module>> {
    let next = following(edges);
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
        let knot: BTreeSet<Module> = ahead
            .iter()
            .filter(|other| reach(other).contains(node))
            .cloned()
            .collect();
        judged.extend(knot.iter().cloned());
        found.push(knot.into_iter().collect());
    }
    found
}

/// Returns each line that makes an edge inside a knot, in the order of its
/// file and line.
#[must_use]
pub fn on_knots(edges: &[Edge]) -> Vec<OnKnot> {
    let next = following(edges);
    let mut found: BTreeMap<(String, u32), OnKnot> = BTreeMap::new();
    for knot in knots(edges) {
        let set: BTreeSet<Module> = knot.iter().cloned().collect();
        let inside = edges
            .iter()
            .filter(|edge| set.contains(&edge.from) && set.contains(&edge.to));
        for edge in inside {
            for (file, line) in &edge.at {
                found
                    .entry((file.clone(), *line))
                    .and_modify(|on| on.to.push(edge.to.clone()))
                    .or_insert_with(|| OnKnot {
                        file: file.clone(),
                        line: *line,
                        from: edge.from.clone(),
                        to: vec![edge.to.clone()],
                        back: way(&next, &set, &edge.to, &edge.from),
                        knot: knot.clone(),
                    });
            }
        }
    }
    found.into_values().collect()
}

/// The shortest way from `start` to `goal`, through `set` alone.
fn way(
    next: &BTreeMap<&Module, Vec<&Edge>>,
    set: &BTreeSet<Module>,
    start: &Module,
    goal: &Module,
) -> Vec<Edge> {
    let mut came: BTreeMap<Module, &Edge> = BTreeMap::new();
    let mut pending = VecDeque::from([start.clone()]);
    while let Some(module) = pending.pop_front() {
        for edge in next.get(&module).into_iter().flatten() {
            if !set.contains(&edge.to) || came.contains_key(&edge.to) {
                continue;
            }
            came.insert(edge.to.clone(), edge);
            if &edge.to == goal {
                let mut steps = vec![(*edge).clone()];
                let mut at = edge.from.clone();
                while &at != start {
                    let Some(back) = came.get(&at) else {
                        return Vec::new();
                    };
                    steps.push((*back).clone());
                    at = back.from.clone();
                }
                steps.reverse();
                return steps;
            }
            pending.push_back(edge.to.clone());
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::{edges, knots, on_knots};
    use crate::map::modules::tree::{Crate, Use, Written};

    /// A module's path, from `a::b`.
    fn module(path: &str) -> Vec<String> {
        path.split("::")
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// A crate of `modules`, each use `(from, path, line)` written in a
    /// `use`, where `again` names `a` again at the root and `c::tests` is a
    /// test's module.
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
                    written: Written::Use,
                    file: format!("{from}.rs"),
                    line: *line,
                })
                .collect(),
            ..Crate::default()
        }
    }

    /// Each line on a knot, as `file:line from -> to back steps in knot`.
    fn found(read: &Crate) -> Vec<String> {
        let name = |module: &Vec<String>| module.join("::");
        on_knots(&edges(read))
            .iter()
            .map(|on| {
                let back: Vec<String> = on
                    .back
                    .iter()
                    .map(|edge| format!("{}>{}", name(&edge.from), name(&edge.to)))
                    .collect();
                format!(
                    "{}:{} {} -> {} back {} in {}",
                    on.file,
                    on.line,
                    name(&on.from),
                    on.to.iter().map(name).collect::<Vec<_>>().join(","),
                    back.join(","),
                    on.knot.iter().map(name).collect::<Vec<_>>().join(","),
                )
            })
            .collect()
    }

    /// Two modules that use each other are a knot at each use, and a parent with its child is none.
    ///
    /// Scenario: `a::x` uses `b` twice, and `b` uses `a` through the name
    /// `again` that the root gives it; `c` uses its child `d`, and `d` its
    /// parent; `b` also uses a crate outside the workspace.
    ///
    /// Expected behavior:
    /// - each of the three uses between `a` and `b` is a line on the knot of
    ///   `a` and `b`, with the way back from the module it uses.
    #[test]
    fn two_modules_that_use_each_other_are_a_knot_at_each_use_and_a_parent_with_its_child_is_none()
    {
        let read = crate_with(
            &["", "a", "a::x", "b", "c", "c::d"],
            &[
                ("a::x", "crate::b::Thing", 3),
                ("a::x", "crate::b::Other", 5),
                ("b", "crate::again::Item", 7),
                ("c", "self::d::Item", 2),
                ("c::d", "super::Item", 4),
                ("b", "std::fmt", 9),
            ],
        );

        assert_eq!(
            found(&read),
            [
                "a::x.rs:3 a -> b back b>a in a,b",
                "a::x.rs:5 a -> b back b>a in a,b",
                "b.rs:7 b -> a back a>b in a,b",
            ]
        );
    }

    /// A module that joins a knot, and a circle inside one, are lines of their own, the whole knot named.
    ///
    /// Scenario: `a` and `b` use each other; `c` comes to use `a`, and `b`
    /// uses `c`, so `c` joins them; `a` also uses `c` on a line of its own.
    ///
    /// Expected behavior:
    /// - the one knot is `a`, `b` and `c`;
    /// - each of the five uses is a line on it, each with the shortest way
    ///   back from what it uses.
    #[test]
    fn a_module_that_joins_a_knot_and_a_circle_inside_one_are_lines_of_their_own() {
        let read = crate_with(
            &["", "a", "b", "c"],
            &[
                ("a", "crate::b", 1),
                ("b", "crate::a", 2),
                ("b", "super::c", 3),
                ("c", "crate::a::X", 4),
                ("a", "crate::c", 5),
            ],
        );

        assert_eq!(
            knots(&edges(&read)),
            [vec![module("a"), module("b"), module("c")]]
        );
        assert_eq!(
            found(&read),
            [
                "a.rs:1 a -> b back b>a in a,b,c",
                "a.rs:5 a -> c back c>a in a,b,c",
                "b.rs:2 b -> a back a>b in a,b,c",
                "b.rs:3 b -> c back c>a,a>b in a,b,c",
                "c.rs:4 c -> a back a>c in a,b,c",
            ]
        );
    }

    /// Two knots, the second downstream of the first, are each a knot, and the use between them is on neither.
    ///
    /// Scenario: `a` and `b` use each other, `b` uses `c`, and `c` and `d`
    /// use each other; `c` is reached from the first knot and is not in it.
    ///
    /// Expected behavior:
    /// - the knots are `a` with `b`, and `c` with `d`;
    /// - the use of `c` by `b` is no line on a knot.
    #[test]
    fn a_knot_downstream_of_another_is_a_knot_of_its_own() {
        let read = crate_with(
            &["", "a", "b", "c", "d"],
            &[
                ("a", "crate::b", 1),
                ("b", "crate::a", 2),
                ("b", "crate::c", 3),
                ("c", "crate::d", 4),
                ("d", "crate::c", 5),
            ],
        );

        assert_eq!(
            knots(&edges(&read)),
            [
                vec![module("a"), module("b")],
                vec![module("c"), module("d")]
            ]
        );
        assert!(found(&read).iter().all(|line| !line.starts_with("b.rs:3 ")));
    }

    /// Uses in one direction are no knot, and a test's use is none of them.
    ///
    /// Scenario: `a` uses `b` and `c`, and `b` uses `c`; the test module
    /// `c::tests` uses `a`, which would close a circle if it counted.
    ///
    /// Expected behavior:
    /// - there is no line on a knot.
    #[test]
    fn uses_in_one_direction_are_no_knot_and_a_test_s_use_is_none_of_them() {
        let read = crate_with(
            &["", "a", "b", "c", "c::tests"],
            &[
                ("a", "crate::b", 1),
                ("b", "crate::c", 2),
                ("a", "crate::c", 3),
                ("c::tests", "crate::a", 4),
            ],
        );

        assert_eq!(found(&read), Vec::<String>::new());
    }
}
