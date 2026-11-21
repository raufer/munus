// SPDX-License-Identifier: Apache-2.0
//! The sizes of rule 5 that Clippy cannot hold: a file holds at most 500
//! lines (`STRUCT-001`), and a folder at most 15 modules (`STRUCT-006`). A
//! function's 80 lines are Clippy's `too_many_lines`, with its threshold in
//! `clippy.toml`.
//!
//! The stage lists what it covers from disk: every `.rs` file under each crate
//! that the change affects. A folder's modules are its `.rs` files, its own
//! `mod.rs`, `lib.rs` and `main.rs` aside, and its folders that hold Rust.
//!
//! A file's lines are counted without its tests' docstrings, which every test
//! owes, so that the rule never stands against that one. A docstring's lines
//! are the `///` lines that ast-grep, the tree's one reader of syntax, finds
//! by [`DOCSTRINGS`], asked only of a file past its lines: every other line
//! counts, a blank line, another comment and the doc of anything else among
//! them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::context::Context;
use crate::finding::{Finding, Outcome, ToolFailure, relative};
use crate::rules::crate_folders;
use crate::stage::tool::{Tool, rust_decision};
use crate::stage::{Decision, Kind, Stage};
use crate::system::{Invocation, Parser, System};

/// The id of a file past its lines.
pub const FILE_LINT: &str = "STRUCT-001";

/// The id of a folder past its modules.
pub const FOLDER_LINT: &str = "STRUCT-006";

/// The lines a file holds at most.
pub const FILE_LINES: usize = 500;

/// The modules a folder holds at most.
pub const FOLDER_MODULES: usize = 15;

/// How deep the walk goes under a crate, so that a loop of links ends.
const DEPTH: usize = 32;

/// The rule by which ast-grep finds each line of a test's docstring: a `///`
/// line that stands above a function under an attribute whose path ends in
/// `test`, or under a `cfg_attr` that gives one, three deep, as `TEST-017`
/// reads one, above its attributes or between them and `fn`, with other
/// comments among them. A function inside a block, a function's body or a
/// `const` one, is no test, since the harness does not collect it, so its doc
/// counts.
// jscpd:ignore-start: a test is read by one text here and in the facts of `known`, which `rules.rs` and `weakened.rs` of the tests hold equal
pub const DOCSTRINGS: &str = r"id: test-docstring
language: Rust
utils:
  cfg-attr-test-3:
    kind: token_tree
    has:
      kind: identifier
      regex: ^test$
      follows: { stopBy: end, regex: '^,$' }
      not: { precedes: { regex: '^::$' } }
  cfg-attr-test-2:
    kind: token_tree
    any:
      - matches: cfg-attr-test-3
      - has:
          kind: token_tree
          matches: cfg-attr-test-3
          follows: { kind: identifier, regex: ^cfg_attr$, follows: { stopBy: end, regex: '^,$' } }
  cfg-attr-test-1:
    kind: token_tree
    any:
      - matches: cfg-attr-test-3
      - has:
          kind: token_tree
          matches: cfg-attr-test-2
          follows: { kind: identifier, regex: ^cfg_attr$, follows: { stopBy: end, regex: '^,$' } }
rule:
  kind: line_comment
  regex: ^///([^/]|$)
  precedes:
    stopBy:
      not:
        any: [{ kind: attribute_item }, { kind: line_comment }, { kind: block_comment }]
    kind: function_item
    any:
      - kind: function_item
        follows:
          stopBy:
            not:
              any: [{ kind: attribute_item }, { kind: line_comment }, { kind: block_comment }]
          kind: attribute_item
          regex: ^#\[([A-Za-z0-9_]+::)*test(\((?s:.*)\))?\]$
      - kind: function_item
        follows:
          stopBy:
            not:
              any: [{ kind: attribute_item }, { kind: line_comment }, { kind: block_comment }]
          kind: attribute_item
          has:
            kind: attribute
            all:
              - has: { kind: identifier, regex: ^cfg_attr$ }
              - has: { field: arguments, matches: cfg-attr-test-1 }
  not:
    inside:
      kind: block
      stopBy: end
";
// jscpd:ignore-end

/// The sizes of files and folders.
#[derive(Clone, Copy, Debug)]
pub struct Sizes;

impl Stage for Sizes {
    fn name(&self) -> &'static str {
        "sizes"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        rust_decision(context)
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let mut outcome = Outcome::default();
        for folder in crate_folders(context) {
            let mut shown = Vec::new();
            let mut long = Vec::new();
            for file in sources(system, &context.root.join(&folder)) {
                let path = relative(&file.to_string_lossy(), &context.root);
                match system.read(&file) {
                    Ok(text) if text.lines().count() > FILE_LINES => {
                        long.push((path.clone(), text));
                    }
                    Ok(_) => {}
                    Err(why) => outcome.failures.push(ToolFailure::new(
                        "xtask",
                        &format!("The file `{path}` cannot be read: {why}"),
                        &format!("Make `{path}` readable, and run `cargo xtask verify` again."),
                    )),
                }
                shown.push(path);
            }
            if !long.is_empty() {
                let paths: Vec<&str> = long.iter().map(|(path, _)| path.as_str()).collect();
                match docstrings(context, system, &paths) {
                    Ok(left_out) => {
                        let none = BTreeSet::new();
                        for (path, text) in &long {
                            let lines = left_out.get(path).unwrap_or(&none);
                            outcome.findings.extend(counted_finding(path, text, lines));
                        }
                    }
                    Err(failed) => outcome.absorb(failed),
                }
            }
            outcome.findings.extend(folder_findings(&folder, &shown));
        }
        outcome
    }
}

/// Returns the lines of the tests' docstrings in each of `paths`, by path,
/// each counted from 1, as ast-grep finds them by [`DOCSTRINGS`].
///
/// # Errors
///
/// Returns the failure of ast-grep when it cannot start or fails.
fn docstrings(
    context: &Context,
    system: &dyn System,
    paths: &[&str],
) -> Result<BTreeMap<String, BTreeSet<usize>>, Outcome> {
    let version = context.pin("ast-grep").unwrap_or("its pinned version");
    let tool = Tool::new(
        "ast-grep",
        &format!("Install it with `cargo install --locked ast-grep --version {version}`."),
    );
    let mut args = vec!["--inline-rules", DOCSTRINGS, "--json=stream"];
    args.extend(paths);
    let scan = Invocation::parser(Parser::Scan, &context.home, &args, &context.root);
    let output = tool.launch(system, &scan)?;
    match tool.judge(&scan, &output, Vec::new()) {
        judged if judged.failures.is_empty() => Ok(docstring_lines(&output.stdout, &context.root)),
        judged => Err(judged),
    }
}

/// Returns the line of each match that `ast-grep scan --json=stream` printed,
/// counted from 1, by its file from the root.
fn docstring_lines(stdout: &str, root: &Path) -> BTreeMap<String, BTreeSet<usize>> {
    let mut lines: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    for found in stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
    {
        let file = found.get("file").and_then(Value::as_str);
        let line = found
            .pointer("/range/start/line")
            .and_then(Value::as_u64)
            .and_then(|line| usize::try_from(line).ok());
        if let (Some(file), Some(line)) = (file, line) {
            // ast-grep counts lines from 0.
            lines
                .entry(relative(file, root))
                .or_default()
                .insert(line + 1);
        }
    }
    lines
}

/// Every `.rs` file under `folder`, sorted; hidden folders and `target` are
/// left out.
fn sources(system: &dyn System, folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![(folder.to_path_buf(), 0)];
    while let Some((directory, depth)) = pending.pop() {
        for entry in system.list(&directory) {
            let name = entry
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            if name.is_empty() || name.starts_with('.') || name == "target" {
                continue;
            }
            if entry.extension().is_some_and(|extension| extension == "rs") {
                found.push(entry);
            } else if depth < DEPTH {
                pending.push((entry, depth + 1));
            }
        }
    }
    found.sort();
    found
}

/// Returns the finding for a file past its lines, at its first line past
/// them, or `None` when it fits; every line counts.
#[must_use]
pub fn file_finding(path: &str, text: &str) -> Option<Finding> {
    counted_finding(path, text, &BTreeSet::new())
}

/// Returns the finding for a file past its lines when the lines of
/// `left_out`, each counted from 1, are not counted: at its first counted line
/// past them, or `None` when it fits. Its message says how many lines were
/// left out, when any were.
#[must_use]
pub fn counted_finding(path: &str, text: &str, left_out: &BTreeSet<usize>) -> Option<Finding> {
    let counted: Vec<usize> = (1..=text.lines().count())
        .filter(|line| !left_out.contains(line))
        .collect();
    let lines = counted.len();
    let first_past = counted.get(FILE_LINES)?;
    let skipped = text.lines().count().saturating_sub(lines);
    let message = if skipped == 0 {
        format!("The file holds {lines} lines, and a file holds at most {FILE_LINES}.")
    } else {
        format!(
            "The file holds {lines} lines, not counting the {skipped} lines of its tests' docstrings, and a file holds at most {FILE_LINES}."
        )
    };
    Some(Finding::new(
        FILE_LINT,
        path,
        u32::try_from(*first_past).unwrap_or(u32::MAX),
        &message,
        "Split the file by concern into modules of at most 500 lines each, and move each module's tests with it.",
    ))
}

/// Returns the findings for the folders past their modules under the crate
/// at `root`, given the path of every Rust file under it, from the
/// repository's root. Each finding is at the folder's own module file, or at
/// the folder when it has none.
#[must_use]
pub fn folder_findings(root: &str, paths: &[String]) -> Vec<Finding> {
    let prefix = if root.is_empty() {
        String::new()
    } else {
        format!("{root}/")
    };
    let mut modules: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for path in paths {
        let Some(inner) = path.strip_prefix(&prefix) else {
            continue;
        };
        let parts: Vec<&str> = inner.split('/').collect();
        for (depth, child) in parts.iter().enumerate().skip(1) {
            let folder = format!(
                "{prefix}{}",
                parts.get(..depth).unwrap_or_default().join("/")
            );
            let name = if depth + 1 == parts.len() {
                match child.strip_suffix(".rs") {
                    Some("mod" | "lib" | "main") | None => continue,
                    Some(stem) => stem,
                }
            } else {
                child
            };
            modules.entry(folder).or_default().insert(name.to_owned());
        }
    }
    modules
        .into_iter()
        .filter(|(_, names)| names.len() > FOLDER_MODULES)
        .map(|(folder, names)| {
            let own = [
                format!("{folder}/mod.rs"),
                format!("{folder}.rs"),
                format!("{folder}/lib.rs"),
                format!("{folder}/main.rs"),
            ];
            let at = own
                .into_iter()
                .find(|candidate| paths.contains(candidate))
                .unwrap_or_else(|| folder.clone());
            Finding::new(
                FOLDER_LINT,
                &at,
                1,
                &format!(
                    "The folder `{folder}` holds {} modules, and a folder holds at most {FOLDER_MODULES}.",
                    names.len()
                ),
                "Group related modules into a folder of their own, so that each folder holds at most 15.",
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::Path;

    use super::{docstring_lines, file_finding, folder_findings};

    /// A file of 500 lines fits, and one of 501 is found at line 501.
    ///
    /// Scenario: a crate's root of 500 lines, then the same file of 501 lines,
    /// none of them a test's docstring.
    ///
    /// Expected behavior:
    /// - the file of 500 lines gives no finding;
    /// - the file of 501 lines gives the whole finding
    ///   ``[STRUCT-001] a/src/lib.rs:501: The file holds 501 lines, and a file holds at most 500. — fix: Split the file by concern into modules of at most 500 lines each, and move each module's tests with it.``.
    #[test]
    fn a_file_of_500_lines_fits_and_one_of_501_is_found_at_line_501() {
        assert_eq!(file_finding("a/src/lib.rs", &"x\n".repeat(500)), None);

        let found = file_finding("a/src/lib.rs", &"x\n".repeat(501)).map(|f| f.to_string());

        assert_eq!(
            found.as_deref(),
            Some(
                "[STRUCT-001] a/src/lib.rs:501: The file holds 501 lines, and a file holds at most 500. — fix: Split the file by concern into modules of at most 500 lines each, and move each module's tests with it."
            )
        );
    }

    /// Each match of ast-grep is a line counted from 1, of its file from the
    /// root.
    ///
    /// Scenario: what `ast-grep scan --json=stream` prints for two matches in
    /// one file, which it names from the root of the tree, on its first line
    /// and its sixth, which it counts from 0; and a line that is no match.
    ///
    /// Expected behavior:
    /// - the file is named from the root, and its lines are the first and the
    ///   sixth.
    #[test]
    fn each_match_is_a_line_counted_from_one_of_its_file_from_the_root() {
        let printed = concat!(
            r#"{"file":"/r/a/src/lib.rs","range":{"start":{"line":0,"column":0}}}"#,
            "\n",
            r#"{"file":"/r/a/src/lib.rs","range":{"start":{"line":5,"column":4}}}"#,
            "\nnot a match\n",
        );

        let lines = docstring_lines(printed, Path::new("/r"));

        assert_eq!(
            lines,
            BTreeMap::from([("a/src/lib.rs".to_owned(), BTreeSet::from([1, 6]))])
        );
    }

    fn paths(folder: &str, count: usize) -> Vec<String> {
        (0..count)
            .map(|index| format!("{folder}/m{index:02}.rs"))
            .collect()
    }

    /// A folder of 15 modules fits, and one of 16 is found at its module's
    /// file.
    ///
    /// Scenario: a folder `a/src/stages` with its `mod.rs` and 15 modules, then
    /// the same folder with 16.
    ///
    /// Expected behavior:
    /// - the folder of 15 modules gives no finding;
    /// - the folder of 16 gives the whole finding
    ///   ``[STRUCT-006] a/src/stages/mod.rs:1: The folder `a/src/stages` holds 16 modules, and a folder holds at most 15. — fix: Group related modules into a folder of their own, so that each folder holds at most 15.``.
    #[test]
    fn a_folder_of_15_modules_fits_and_one_of_16_is_found_at_its_module_file() {
        let mut fifteen = paths("a/src/stages", 15);
        fifteen.push("a/src/stages/mod.rs".to_owned());
        assert_eq!(folder_findings("a", &fifteen), []);

        let mut sixteen = paths("a/src/stages", 16);
        sixteen.push("a/src/stages/mod.rs".to_owned());
        let found: Vec<String> = folder_findings("a", &sixteen)
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            found,
            [
                "[STRUCT-006] a/src/stages/mod.rs:1: The folder `a/src/stages` holds 16 modules, and a folder holds at most 15. — fix: Group related modules into a folder of their own, so that each folder holds at most 15."
            ]
        );
    }

    /// A folder that holds Rust is one module with its file, and the crate's
    /// root files are none.
    ///
    /// Scenario: a crate's `src` with 13 modules, the root files `lib.rs` and
    /// `main.rs`, a module `rules` with its file and its folder, and a folder
    /// `deep` that holds Rust two levels down; then the same with one module
    /// more.
    ///
    /// Expected behavior:
    /// - the first gives no finding, its 15 modules counted with `rules` once
    ///   and `deep` once;
    /// - with one module more, it gives one finding;
    /// - that finding is at line 1 of `a/src/lib.rs`, and says the folder holds
    ///   16 modules.
    #[test]
    fn a_folder_that_holds_rust_is_one_module_with_its_file_and_the_root_files_are_none() {
        let mut files = paths("a/src", 13);
        files.extend(
            [
                "lib.rs",
                "main.rs",
                "rules.rs",
                "rules/size.rs",
                "deep/x/y.rs",
            ]
            .map(|file| format!("a/src/{file}")),
        );

        // 13 files, `rules` once for its file and its folder, and `deep`.
        assert_eq!(folder_findings("a", &files), []);
        files.push("a/src/one_more.rs".to_owned());
        let found = folder_findings("a", &files);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].path.as_str(), found[0].line), ("a/src/lib.rs", 1));
        assert!(found[0].message.contains("holds 16 modules"));
    }
}
