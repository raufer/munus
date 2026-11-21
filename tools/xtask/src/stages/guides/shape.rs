// SPDX-License-Identifier: Apache-2.0
//! `GUIDE-003`: the required hubs exist and every hub has a class; a hub's
//! header holds no heading and a dozen lines at most; its sections are the
//! fixed ones, each once, in the fixed order; `## Language` is where its
//! class requires it and nowhere else; and its generated first line and map
//! are present, placed and closed, each line with its source. Whether they
//! are current is the stage `gen`'s.

use crate::finding::Finding;
use crate::finding::lints::House;
use crate::stages::guides::Scope;
use crate::stages::guides::class::{Class, MEMBERS};
use crate::stages::guides::generated;
use crate::stages::guides::markdown::{self, Block, Heading, LINE, MAP, begin, end};
use crate::stages::guides::tree::{Source, Tree, hub_path};

/// The lint's id.
pub const ID: House = House::Guide003;

/// The sections of a hub, in their fixed order.
pub const SECTIONS: [&str; 5] = ["Rules", "Map", "Language", "Commands", "Pointers"];

/// The most lines a hub's header holds.
pub const HEADER_LINES: usize = 12;

/// Returns `GUIDE-003`'s findings over the hubs and the places that
/// `scope` judges.
#[must_use]
pub fn findings(tree: &Tree, scope: &Scope) -> Vec<Finding> {
    let mut found = Vec::new();
    for folder in tree.required.iter().filter(|folder| scope.covers(folder)) {
        if !tree.hubs.contains_key(folder) {
            found.push(missing(tree, folder));
        }
    }
    for (folder, text) in tree.hubs.iter().filter(|(folder, _)| scope.covers(folder)) {
        match tree.class(folder) {
            Some(class) => found.extend(hub(tree, folder, text, class)),
            None => found.push(Finding::new(
                ID,
                &hub_path(folder),
                1,
                "No hub belongs here: the folder is no crate outside `tools/`, no folder between a crate and the root and no member, and the list in `tools/xtask/src/stages/guides/class.rs` gives it no class",
                "Move each of its rules to the hub of the folder above, and remove this hub",
            )),
        }
    }
    for (folder, source) in tree
        .sources
        .iter()
        .filter(|(folder, _)| scope.covers(folder))
    {
        if let Source::Doc { file, line: None } = source {
            found.push(Finding::new(
                ID,
                file,
                1,
                &format!("The file has no first `//!` line, and the hub of `{folder}/` and the map above it take their line from it"),
                "Open the file's documentation with a `//!` line that says in one sentence what the unit is",
            ));
        }
    }
    found
}

/// The finding of a required hub that is missing.
fn missing(tree: &Tree, folder: &str) -> Finding {
    let path = hub_path(folder);
    let what = if folder.is_empty() {
        "The repository has no root hub".to_owned()
    } else if tree.crates.iter().any(|home| home == folder) {
        format!("The crate `{folder}` has no hub, and every crate has one")
    } else if MEMBERS.contains(&folder) {
        format!("The member `{folder}` has no hub, and every member has one")
    } else {
        format!(
            "The folder `{folder}` lies between a crate or a member and the root and has no hub, and every such folder has one"
        )
    };
    let mut parts = Vec::new();
    if generated::first_line(tree, folder).is_some() {
        parts.push(format!(
            "`{}` and `{}` on its first two lines",
            begin(LINE),
            end(LINE)
        ));
    }
    parts.push("`## Rules` with what holds there".to_owned());
    if !generated::map(tree, folder).is_empty() {
        parts.push(format!(
            "`## Map` holding `{}` and `{}`",
            begin(MAP),
            end(MAP)
        ));
    }
    if tree.class(folder).is_some_and(Class::speaks) {
        parts.push("`## Language`".to_owned());
    }
    Finding::new(
        ID,
        &path,
        1,
        &what,
        &format!(
            "Write `{path}`, short, from what is in fact under the folder: {}; then run `cargo xtask gen`, which writes the generated lines",
            parts.join(", ")
        ),
    )
}

/// The findings of one hub that has a class.
fn hub(tree: &Tree, folder: &str, text: &str, class: Class) -> Vec<Finding> {
    let path = hub_path(folder);
    let headings = markdown::headings(text);
    let mut found = header(&path, text, &headings);
    let sections: Vec<&Heading> = headings
        .iter()
        .filter(|heading| heading.level == 2)
        .collect();
    found.extend(order(&path, &sections));
    let language = sections.iter().find(|heading| heading.title == "Language");
    match (class.speaks(), language) {
        (true, None) => found.push(Finding::new(
            ID,
            &path,
            1,
            &format!("The hub is {} and has no `## Language`", class.name()),
            "Add `## Language` after `## Map`, with what the unit owns, reads from below, translates at and never says",
        )),
        (false, Some(heading)) => found.push(Finding::new(
            ID,
            &path,
            heading.line,
            &format!("The hub is {} and carries `## Language`, which only the workspace hub and a language hub carry", class.name()),
            "Move its words to the unit's `### <crate>` block in the nearest language hub above, and remove the section",
        )),
        (true, Some(_)) | (false, None) => {}
    }
    found.extend(first_line(tree, folder, &path, text));
    found.extend(map(tree, folder, &path, text, &sections));
    found
}

/// The findings of a hub's header: the lines before its first section.
fn header(path: &str, text: &str, headings: &[Heading]) -> Vec<Finding> {
    let end = headings
        .iter()
        .find(|heading| heading.level == 2)
        .map_or(usize::MAX, |heading| heading.line as usize - 1);
    let mut found: Vec<Finding> = headings
        .iter()
        .filter(|heading| (heading.line as usize) <= end && heading.level != 2)
        .map(|heading| {
            Finding::new(
                ID,
                path,
                heading.line,
                &format!("The header holds the heading `{}`, and a hub's header holds none", heading.title),
                "Remove the heading: the header opens with the one sentence that says what the unit is",
            )
        })
        .collect();
    let lines = text
        .lines()
        .take(end)
        .collect::<Vec<_>>()
        .iter()
        .rposition(|line| !line.trim().is_empty())
        .map_or(0, |last| last + 1);
    if lines > HEADER_LINES {
        found.push(Finding::new(
            ID,
            path,
            u32::try_from(HEADER_LINES + 1).unwrap_or(u32::MAX),
            &format!("The header holds {lines} lines, and a hub's header holds {HEADER_LINES} at most"),
            "Keep in the header what the unit is, its row and layer and what it may import, and move the rest to the section that owns it",
        ));
    }
    found
}

/// The findings of a hub's sections: one beyond the fixed ones, one given
/// twice, and one out of the fixed order.
fn order(path: &str, sections: &[&Heading]) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut placed: Vec<(&Heading, usize)> = Vec::new();
    for heading in sections {
        let Some(rank) = SECTIONS.iter().position(|title| *title == heading.title) else {
            found.push(Finding::new(
                ID,
                path,
                heading.line,
                &format!("`## {}` is no section of a hub, which holds {} alone", heading.title, fixed()),
                "Move its lines to the section that owns them, or to the page that is their one home, and remove the heading",
            ));
            continue;
        };
        if let Some((first, _)) = placed.iter().find(|(_, earlier)| *earlier == rank) {
            found.push(Finding::new(
                ID,
                path,
                heading.line,
                &format!(
                    "`## {}` is given again, first at line {}",
                    heading.title, first.line
                ),
                "Merge the two into one section",
            ));
            continue;
        }
        placed.push((heading, rank));
    }
    let kept = rising(&placed.iter().map(|(_, rank)| *rank).collect::<Vec<_>>());
    for (at, (heading, _)) in placed.iter().enumerate() {
        if !kept.contains(&at) {
            found.push(Finding::new(
                ID,
                path,
                heading.line,
                &format!(
                    "`## {}` is out of order: a hub's sections run {}",
                    heading.title,
                    fixed()
                ),
                "Move the section to its place in that order",
            ));
        }
    }
    found
}

/// The positions of the longest run of `ranks` that never falls, the
/// earliest such run where several are as long: what stays in place.
fn rising(ranks: &[usize]) -> Vec<usize> {
    let mut best: Vec<(usize, Option<usize>)> = Vec::new();
    for (at, rank) in ranks.iter().enumerate() {
        let before = ranks
            .iter()
            .take(at)
            .enumerate()
            .filter(|(_, earlier)| *earlier <= rank)
            .filter_map(|(index, _)| best.get(index).map(|(length, _)| (index, *length)))
            .max_by_key(|(index, length)| (*length, usize::MAX - index));
        best.push(before.map_or((1, None), |(index, length)| (length + 1, Some(index))));
    }
    let mut at = best
        .iter()
        .enumerate()
        .max_by_key(|(index, (length, _))| (*length, usize::MAX - index))
        .map(|(index, _)| index);
    let mut kept = Vec::new();
    while let Some(index) = at {
        kept.push(index);
        at = best.get(index).and_then(|(_, previous)| *previous);
    }
    kept
}

/// The fixed sections, in order, as a finding names them.
fn fixed() -> String {
    SECTIONS
        .iter()
        .map(|title| format!("`## {title}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The findings of a hub's generated first line.
fn first_line(tree: &Tree, folder: &str, path: &str, text: &str) -> Option<Finding> {
    let block = markdown::block(text, LINE);
    match (generated::first_line(tree, folder), block) {
        (
            Some(_),
            Some(Block {
                first: 0,
                last: Some(_),
                ..
            }),
        )
        | (None, None) => None,
        (
            Some(_),
            Some(Block {
                first: 0,
                opens,
                last: None,
            }),
        ) => Some(unclosed(path, opens, LINE)),
        (Some(_), _) => Some(Finding::new(
            ID,
            path,
            1,
            "The hub's first line is not generated, and the first line of a crate's, a row's, a context's or a layer's hub is its unit's own line",
            &format!(
                "Put `{}` and `{}` on the hub's first two lines, and run `cargo xtask gen`",
                begin(LINE),
                end(LINE)
            ),
        )),
        (None, Some(found)) => Some(Finding::new(
            ID,
            path,
            found.opens,
            "The hub has a generated first line, and its folder has no line of its own to give it",
            "Remove the markers, and keep the line as hand text",
        )),
    }
}

/// The findings of a hub's generated map.
fn map(
    tree: &Tree,
    folder: &str,
    path: &str,
    text: &str,
    sections: &[&Heading],
) -> Option<Finding> {
    let lines = generated::map(tree, folder);
    let heading = sections.iter().position(|heading| heading.title == "Map");
    let Some(block) = markdown::block(text, MAP) else {
        if lines.is_empty() {
            return None;
        }
        let at = heading
            .and_then(|index| sections.get(index))
            .map_or(1, |heading| heading.line);
        return Some(Finding::new(
            ID,
            path,
            at,
            &format!(
                "The hub has no generated map, and its folder holds {} unit(s) that the map lists",
                lines.len()
            ),
            &format!(
                "Put `{}` and `{}` on lines of their own under `## Map`, and run `cargo xtask gen`",
                begin(MAP),
                end(MAP)
            ),
        ));
    };
    if lines.is_empty() {
        return Some(Finding::new(
            ID,
            path,
            block.opens,
            "The hub has a generated map, and its folder holds no crate and no place that a map lists",
            "Remove the markers and keep their lines as hand text, or remove `## Map` when nothing is left in it",
        ));
    }
    let inside = heading.is_some_and(|index| {
        let starts = sections.get(index).map_or(u32::MAX, |heading| heading.line);
        let stops = sections
            .get(index + 1)
            .map_or(u32::MAX, |heading| heading.line);
        starts < block.opens && block.opens < stops
    });
    if !inside {
        return Some(Finding::new(
            ID,
            path,
            block.opens,
            "The generated map sits outside `## Map`",
            "Move its markers under `## Map`, and run `cargo xtask gen`",
        ));
    }
    block
        .last
        .is_none()
        .then(|| unclosed(path, block.opens, MAP))
}

/// The finding of a block that never closes.
fn unclosed(path: &str, line: u32, kind: &str) -> Finding {
    Finding::new(
        ID,
        path,
        line,
        &format!("The generated {kind} never closes before the next heading"),
        &format!("Put `{}` on a line of its own after its lines", end(kind)),
    )
}

#[cfg(test)]
mod tests {
    use super::rising;

    /// What stays in place among a hub's sections is the longest run of their
    /// ranks that never falls.
    ///
    /// Scenario: four lists of ranks: in order; one whose first rank is out of
    /// place; two that fall; and none.
    ///
    /// Expected behavior:
    /// - in the ordered list, every position stays, given from the last;
    /// - in the list whose first is out of place, the three after it stay;
    /// - of the two that fall, the first, the earliest of the longest runs,
    ///   stays;
    /// - the empty list keeps no position.
    #[test]
    fn what_stays_in_place_is_the_longest_run_that_never_falls() {
        assert_eq!(rising(&[0, 1, 2, 3, 4]), [4, 3, 2, 1, 0]);
        assert_eq!(rising(&[4, 0, 1, 2]), [3, 2, 1]);
        assert_eq!(rising(&[1, 0]), [0]);
        assert_eq!(rising(&[]), Vec::<usize>::new());
    }
}
