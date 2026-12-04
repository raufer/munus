// SPDX-License-Identifier: Apache-2.0
//! The semantic tier's rules and their labelled cases, read from the tree and
//! held to their form before perch is asked anything.
//!
//! A rule is an entry of a YAML file under `.perch/rules/`, at any depth, as
//! perch reads them: a list of rules, each with its `name`. A rule states
//! `gate: false` unless [`super::GATING`] names it, since perch reads a rule
//! with no `gate` as one that fails its scan. Each rule holds its cases under
//! `.perch/cases/<rule>/`, one TOML file each, and at least one of each
//! label: a breach, which the rule must find, and a hold, which it must pass.
//! A case states its `label`, where it comes `from` (`tree`, a copy of the
//! tree's code, or `written`), `why` it bears its label, its `unit` (a path,
//! or a path and a function after `::`), and each `[[file]]` it needs, a path
//! and its text, among them the unit's. A case's files are never under
//! `.perch/`, which perch never reads as code.
//!
//! A root `perch.yaml` or `.env` stops the tier before perch starts: perch
//! reads the first for what it asks, and loads the second into its own
//! environment, where it could send the key to another endpoint. Their
//! presence is read from the root's listing, never their text.

use std::path::{Path, PathBuf};

use serde_json::Value;
use toml::de::{DeTable, DeValue};

use crate::finding::lints::Staged;
use crate::finding::{Finding, relative};
use crate::system::System;

/// The tier's folder, from the root.
pub const FOLDER: &str = ".perch";

/// The folder of the rules, from the root.
pub const RULES: &str = ".perch/rules";

/// The folder of the labelled cases, from the root: one folder for each rule.
pub const CASES: &str = ".perch/cases";

/// The files at the root that stop the tier before perch starts.
pub const BLOCKERS: [&str; 2] = ["perch.yaml", ".env"];

/// Holds one rule as the tier reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    /// The rule's name, which perch prints as its code.
    pub name: String,
    /// The file that holds it, from the root.
    pub file: String,
    /// The line of its `name`.
    pub line: u32,
    /// Whether a break of it fails a run: it gates, and `GATING` names it.
    pub gates: bool,
    /// Its `min` as its file writes it, or null: the floor that perch raises
    /// a break of it past.
    pub min: Value,
}

/// Names a case's label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    /// The rule must find a break in the case's unit.
    Breach,
    /// The rule must pass the case's unit.
    Holds,
}

/// Holds one labelled case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    /// The case's file, from the root.
    pub path: String,
    /// The rule it is a case of: the name of its folder.
    pub rule: String,
    /// What the rule must answer.
    pub label: Label,
    /// The unit perch is asked about: a path, or a path and a function.
    pub unit: String,
    /// Each file the case needs, its path and its text.
    pub files: Vec<(String, String)>,
    /// The case's whole text, which names its folder of work.
    pub text: String,
}

/// Holds what the tree gives the tier: its rules, their cases, the findings
/// of their form, and whether a root file stops perch from starting.
#[derive(Debug, Default)]
pub struct Tree {
    /// Every rule, in the order its files are read.
    pub rules: Vec<Rule>,
    /// Every case that reads, in its folder's order.
    pub cases: Vec<Case>,
    /// The findings of the rules' and the cases' form.
    pub findings: Vec<Finding>,
    /// Whether a root `perch.yaml` or `.env` stops perch from starting.
    pub blocked: bool,
}

impl Tree {
    /// Returns the cases of the rule `name`.
    #[must_use]
    pub fn cases_of(&self, name: &str) -> Vec<&Case> {
        self.cases.iter().filter(|case| case.rule == name).collect()
    }
}

/// Reads the rules and the cases of the tier's folder `perch`, which is
/// [`FOLDER`] of the root that holds it, and the root's files that stop the
/// tier, and holds them to their form; `gating` names the rules their owner
/// approved to gate. It is given the folder, not the root, so that a test
/// names what it reads by a written path.
#[must_use]
pub fn read(perch: &Path, system: &dyn System, gating: &[&str]) -> Tree {
    let root = perch.parent().unwrap_or(perch);
    let mut tree = Tree::default();
    let listed = system.list(root);
    for blocker in BLOCKERS {
        if listed
            .iter()
            .any(|entry| entry.file_name().is_some_and(|name| name == blocker))
        {
            tree.blocked = true;
            tree.findings.push(Finding::new(
                Staged::Semantic,
                blocker,
                1,
                &format!("The root holds `{blocker}`, which perch reads before it asks anything: a `perch.yaml` changes what it asks, and a `.env` is loaded into its environment, where it could send the key to another endpoint; so perch was not started"),
                &format!("Remove `{blocker}`; the tier's rules live in `{RULES}/`, and perch takes no setting from the tree."),
            ));
        }
    }
    for file in files(system, &root.join(RULES), &["yaml", "yml"]) {
        rules_of(&mut tree, system, &file, root, gating);
    }
    for folder in system.list(&root.join(CASES)) {
        let rule = folder
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        for file in files(system, &folder, &["toml"]) {
            case_of(&mut tree, system, &file, root, &rule);
        }
    }
    covered(&mut tree);
    tree
}

/// The files under `folder`, at any depth, whose extension is one of
/// `extensions`, sorted.
fn files(system: &dyn System, folder: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in system.list(folder) {
        let named = entry
            .extension()
            .is_some_and(|extension| extensions.iter().any(|wanted| extension == *wanted));
        if named {
            found.push(entry);
        } else {
            found.extend(files(system, &entry, extensions));
        }
    }
    found.sort();
    found
}

/// Reads the rules of one file.
fn rules_of(tree: &mut Tree, system: &dyn System, file: &Path, root: &Path, gating: &[&str]) {
    let shown = relative(&file.display().to_string(), root);
    let refused = |why: &str| {
        Finding::new(
            Staged::Semantic,
            &shown,
            1,
            &format!(
                "The rule file cannot be read as perch reads it, a YAML list of rules each with a `name`: {why}"
            ),
            "Write the file as a list of rules, each a map with its `name`, `ensure` and `gate: false`.",
        )
    };
    let text = match system.read(file) {
        Ok(text) => text,
        Err(why) => return tree.findings.push(refused(&why)),
    };
    let list = match crate::ci::shape::parse(&text) {
        Ok(Value::Array(list)) => list,
        Ok(_) => return tree.findings.push(refused("it is not a list")),
        Err(why) => return tree.findings.push(refused(&why)),
    };
    for entry in list {
        let Some(name) = entry.get("name").and_then(Value::as_str) else {
            tree.findings.push(refused("an entry has no `name`"));
            continue;
        };
        let line = text
            .lines()
            .position(|line| {
                let line = line.trim().trim_start_matches("- ").trim();
                line.strip_prefix("name:")
                    .is_some_and(|value| value.trim().trim_matches('"') == name)
            })
            .and_then(|at| u32::try_from(at + 1).ok())
            .unwrap_or(1);
        let gates = entry.get("gate") != Some(&Value::Bool(false));
        let approved = gating.contains(&name);
        if gates && !approved {
            tree.findings.push(Finding::new(
                Staged::Semantic,
                &shown,
                line,
                &format!("The rule `{name}` gates: perch reads a rule with no `gate: false` as one whose break fails a run, and no rule gates until its owner approves it in `GATING` of `tools/xtask/src/args/semantic.rs`"),
                &format!("Give the rule `{name}` the line `gate: false`; it reports each break, and gates once its measured cases are approved and `GATING` names it."),
            ));
        }
        if tree.rules.iter().any(|rule| rule.name == name) {
            tree.findings.push(Finding::new(
                Staged::Semantic,
                &shown,
                line,
                &format!(
                    "A second rule is named `{name}`, and perch keeps only the one it reads last"
                ),
                "Give each rule a name of its own.",
            ));
            continue;
        }
        tree.rules.push(Rule {
            name: name.to_owned(),
            file: shown.clone(),
            line,
            gates: gates && approved,
            min: entry.get("min").cloned().unwrap_or(Value::Null),
        });
    }
}

/// Reads one case of the rule `rule`.
fn case_of(tree: &mut Tree, system: &dyn System, file: &Path, root: &Path, rule: &str) {
    let shown = relative(&file.display().to_string(), root);
    let parsed = system.read(file).and_then(|text| {
        let case = parse_case(&text, &shown, rule)?;
        Ok(case)
    });
    match parsed {
        Ok(case) => tree.cases.push(case),
        Err(why) => tree.findings.push(Finding::new(
            Staged::Semantic,
            &shown,
            1,
            &format!("The case cannot be read: {why}"),
            "Write the case as `label` (`breach` or `holds`), `from` (`tree` or `written`), `why`, `unit` and one `[[file]]` for each file it needs, the unit's among them.",
        )),
    }
}

/// Reads a case's text, or says what it lacks.
fn parse_case(text: &str, path: &str, rule: &str) -> Result<Case, String> {
    let document = DeTable::parse(text).map_err(|error| error.to_string())?;
    let table = document.get_ref();
    let word = |key: &str| -> Result<String, String> {
        table
            .get(key)
            .and_then(|value| value.get_ref().as_str())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| format!("it states no `{key}`"))
    };
    let label = match word("label")?.as_str() {
        "breach" => Label::Breach,
        "holds" => Label::Holds,
        other => return Err(format!("its `label` is `{other}`, not `breach` or `holds`")),
    };
    let from = word("from")?;
    if from != "tree" && from != "written" {
        return Err(format!("its `from` is `{from}`, not `tree` or `written`"));
    }
    word("why")?;
    let unit = word("unit")?;
    let files = match table.get("file").map(toml::Spanned::get_ref) {
        Some(DeValue::Array(list)) => list
            .iter()
            .map(|item| match item.get_ref() {
                DeValue::Table(file) => {
                    let field =
                        |key: &str| file.get(key).and_then(|value| value.get_ref().as_str());
                    match (field("path"), field("text")) {
                        (Some(path), Some(text)) => Ok((path.to_owned(), text.to_owned())),
                        _ => Err("a `[[file]]` states no `path` or no `text`".to_owned()),
                    }
                }
                DeValue::String(_)
                | DeValue::Integer(_)
                | DeValue::Float(_)
                | DeValue::Boolean(_)
                | DeValue::Datetime(_)
                | DeValue::Array(_) => Err("a `file` is not a table".to_owned()),
            })
            .collect::<Result<Vec<_>, String>>()?,
        Some(_) | None => return Err("it holds no `[[file]]`".to_owned()),
    };
    if let Some((bad, _)) = files.iter().find(|(file, _)| !plain(file)) {
        return Err(format!(
            "the file `{bad}` is not a plain path from the root outside `.perch/`"
        ));
    }
    let unit_path = unit
        .split_once("::")
        .map_or(unit.as_str(), |(file, _)| file);
    if !files.iter().any(|(file, _)| file == unit_path) {
        return Err(format!(
            "its `unit` names `{unit_path}`, which no `[[file]]` holds"
        ));
    }
    Ok(Case {
        path: path.to_owned(),
        rule: rule.to_owned(),
        label,
        unit,
        files,
        text: text.to_owned(),
    })
}

/// Whether a case's file is a plain path from the root: relative, with no
/// `..`, and outside `.perch/` and the files that stop the tier.
fn plain(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path
            .split('/')
            .any(|part| part.is_empty() || part == ".." || part == ".")
        && !path.starts_with(".perch/")
        && !BLOCKERS.contains(&path)
}

/// The findings of a rule without a case of each label, and of a case of a
/// rule that no file holds.
fn covered(tree: &mut Tree) {
    let mut found = Vec::new();
    for rule in &tree.rules {
        let cases = tree.cases_of(&rule.name);
        for (label, word) in [(Label::Breach, "a breach"), (Label::Holds, "a hold")] {
            if !cases.iter().any(|case| case.label == label) {
                found.push(Finding::new(
                    Staged::Semantic,
                    &rule.file,
                    rule.line,
                    &format!("The rule `{}` holds no case that is {word} under `{CASES}/{}/`, so how often it judges right cannot be measured", rule.name, rule.name),
                    &format!("Add a case labelled `{}` under `{CASES}/{}/`, from the tree or written to the rule's form, with why it bears its label.", if label == Label::Breach { "breach" } else { "holds" }, rule.name),
                ));
            }
        }
    }
    for case in &tree.cases {
        if !tree.rules.iter().any(|rule| rule.name == case.rule) {
            found.push(Finding::new(
                Staged::Semantic,
                &case.path,
                1,
                &format!("The case is one of the rule `{}`, which no file of `{RULES}/` holds", case.rule),
                "Move the case to the folder of the rule it is a case of, or remove it with its rule.",
            ));
        }
    }
    tree.findings.extend(found);
}
