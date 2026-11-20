// SPDX-License-Identifier: Apache-2.0
//! The shape that every workflow and every action of the repository holds,
//! read line by line from files written in the repository's own layout: two
//! spaces a level, a job at the second column under `jobs:`. On a pull
//! request GitHub runs the pull request's own workflow, so a change could
//! weaken the gate and pass it; this check, the code owners' review of
//! `.github/` and zizmor stand against that.
//!
//! | Rule | Why |
//! |---|---|
//! | the workflow states `permissions: {}` at its top, and each job its own `permissions` | a job holds the least it needs |
//! | each job states `timeout-minutes` | a job that hangs ends |
//! | no `pull_request_target`, no `paths` or `paths-ignore` filter | no job runs a stranger's code with a secret, and the required check always reports |
//! | no `continue-on-error` | a failure is never read as a pass |
//! | every `uses:` is the repository's own action in the self-repository form (`$/…`), or a full commit hash | an action cannot change under the workflow, nor be swapped on disk by an earlier step |
//! | every checkout states `persist-credentials: false` | no later step finds the token on disk |
//! | no `${{ … }}` inside a `run:` script | a value reaches a script only through `env:`, never as code |
//! | every script runs under `bash --noprofile --norc -euo pipefail {0}` | a failing command, an unset variable or a broken pipe stops it |
//! | a job with a `strategy` states `fail-fast: false` | a cancelled leg never hides a real red |
//! | `ci-ok` runs `if: always()` and needs every other job | the required check answers whatever happened |

use crate::finding::Finding;

use super::REQUIRED;

/// The id of every finding of the shape.
pub const LINT: &str = "ci";

/// The one shell that every script runs under.
pub const SHELL: &str = "bash --noprofile --norc -euo pipefail {0}";

/// The findings of one file, each at its line.
struct Found<'p> {
    path: &'p str,
    findings: Vec<Finding>,
}

impl Found<'_> {
    fn at(&mut self, index: usize, what: &str, fix: &str) {
        let line = u32::try_from(index + 1).unwrap_or(u32::MAX);
        self.findings
            .push(Finding::new(LINT, self.path, line, what, fix));
    }
}

/// Returns a finding for each rule that the workflow or action at `path`,
/// whose text is `text`, breaks. An action (`action.yml`) is held to the
/// rules of its steps alone.
#[must_use]
pub fn findings(path: &str, text: &str) -> Vec<Finding> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Found {
        path,
        findings: Vec::new(),
    };
    for (index, line) in lines.iter().enumerate() {
        steps(&mut found, &lines, index, line);
    }
    if path.ends_with("action.yml") {
        shells(&mut found, &lines);
    } else {
        top(&mut found, &lines);
        jobs(&mut found, &lines);
    }
    found.findings
}

/// The rules of one line of a step: its `uses:`, a `continue-on-error` and
/// the script of a `run:`.
fn steps(found: &mut Found<'_>, lines: &[&str], index: usize, line: &str) {
    let trimmed = line.trim_start();
    let key = trimmed.strip_prefix("- ").unwrap_or(trimmed);
    if let Some(value) = key.strip_prefix("uses:").map(str::trim) {
        if !pinned(value) {
            found.at(
                index,
                &format!("`{value}` is not pinned by a full commit hash"),
                "Pin it by its 40-character commit, with its version in a comment, `owner/action@<commit> # vX.Y.Z`; name the repository's own action as `$/<path>`.",
            );
        }
        if value.starts_with("actions/checkout@") && !keeps_no_credentials(lines, index) {
            found.at(
                index,
                "The checkout keeps its credentials on disk",
                "Add `persist-credentials: false` under its `with:`.",
            );
        }
    }
    if key.starts_with("continue-on-error:") {
        found.at(
            index,
            "`continue-on-error` lets a failed step or job read as passed",
            "Remove it; a job that may fail is not one the run is due.",
        );
    }
    if key.starts_with("run:") {
        for script in script(lines, index) {
            if lines.get(script).is_some_and(|text| text.contains("${{")) {
                found.at(
                    script,
                    "An expression is written inside a `run:` script",
                    "Pass the value through the step's `env:`, and read it in the script as `\"$NAME\"`.",
                );
            }
        }
    }
}

/// An action's rule: each step with a script states the one shell.
fn shells(found: &mut Found<'_>, lines: &[&str]) {
    let key = |line: &&str| {
        let trimmed = line.trim_start();
        trimmed.strip_prefix("- ").unwrap_or(trimmed).to_owned()
    };
    let scripts = lines
        .iter()
        .filter(|line| key(line).starts_with("run:"))
        .count();
    let shells = lines
        .iter()
        .filter(|line| key(line) == format!("shell: {SHELL}"))
        .count();
    if scripts > shells {
        let first = lines.iter().position(|line| key(line).starts_with("run:"));
        found.at(
            first.unwrap_or(0),
            &format!("A script of the action does not run under `{SHELL}`"),
            &format!("Give each step with `run:` the line `shell: {SHELL}`."),
        );
    }
}

/// The rules of the workflow as a whole: its permissions, its shell and its
/// triggers.
fn top(found: &mut Found<'_>, lines: &[&str]) {
    if !lines
        .iter()
        .any(|line| line.trim_end() == "permissions: {}")
    {
        found.at(
            0,
            "The workflow does not state `permissions: {}` at its top",
            "Add `permissions: {}` at the top, and grant each job what it uses in its own `permissions`.",
        );
    }
    if !lines
        .iter()
        .any(|line| line.trim() == format!("shell: {SHELL}"))
    {
        found.at(
            opening(lines, "defaults:").unwrap_or(0),
            &format!("The workflow's scripts do not run under `{SHELL}`"),
            &format!("State it once: `defaults:`, `run:`, `shell: {SHELL}`."),
        );
    }
    for (index, line) in opening(lines, "on:").map_or_else(Vec::new, |on| block(lines, on, 0)) {
        let key = line.trim_start();
        if key.starts_with("pull_request_target") {
            found.at(
                index,
                "The workflow runs on `pull_request_target`, which gives a stranger's change the repository's secrets",
                "Run on `pull_request`.",
            );
        }
        if key.starts_with("paths:") || key.starts_with("paths-ignore:") {
            found.at(
                index,
                "A path filter keeps the workflow from running, and its required check from reporting",
                "Remove the filter; `cargo xtask ci plan` decides inside the run what a change is due.",
            );
        }
    }
}

/// The rules of each job, and of `ci-ok` among them.
fn jobs(found: &mut Found<'_>, lines: &[&str]) {
    let jobs: Vec<(usize, &str)> = opening(lines, "jobs:").map_or_else(Vec::new, |start| {
        block(lines, start, 0)
            .into_iter()
            .filter(|(_, line)| indent(line) == 2 && line.trim_end().ends_with(':'))
            .map(|(index, line)| (index, line.trim().trim_end_matches(':')))
            .collect()
    });
    for (index, name) in &jobs {
        let body = block(lines, *index, 2);
        let has = |key: &str| {
            body.iter()
                .any(|(_, line)| indent(line) == 4 && line.trim_start().starts_with(key))
        };
        if !has("timeout-minutes:") {
            found.at(
                *index,
                &format!("The job `{name}` states no `timeout-minutes`"),
                "Give it `timeout-minutes`, with a comment on what the number covers.",
            );
        }
        if !has("permissions:") {
            found.at(
                *index,
                &format!("The job `{name}` states no `permissions`"),
                "Give it `permissions`, the least it uses: `contents: read` to read the tree.",
            );
        }
        if has("strategy:")
            && !body
                .iter()
                .any(|(_, line)| line.trim() == "fail-fast: false")
        {
            found.at(
                *index,
                &format!("The job `{name}` has a `strategy` without `fail-fast: false`"),
                "Add `fail-fast: false`, so that a cancelled leg never hides a real red.",
            );
        }
        if *name != REQUIRED {
            continue;
        }
        if !body.iter().any(|(_, line)| {
            indent(line) == 4 && matches!(line.trim(), "if: ${{ always() }}" | "if: always()")
        }) {
            found.at(*index, &format!("The job `{REQUIRED}` does not run `if: always()`, so a failure before it skips it, and a skipped required check reads as passed"), "Give it `if: ${{ always() }}`.");
        }
        let needs = needs(&body);
        for (_, other) in jobs.iter().filter(|(_, other)| *other != REQUIRED) {
            if !needs.iter().any(|need| need == other) {
                found.at(*index, &format!("The job `{REQUIRED}` does not need `{other}`, so it can answer before `{other}` ends"), &format!("Add `{other}` to its `needs`."));
            }
        }
    }
}

/// The columns before a line's first character.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The index of the top-level line that opens with `key`.
fn opening(lines: &[&str], key: &str) -> Option<usize> {
    lines.iter().position(|line| line.starts_with(key))
}

/// Returns whether a `uses:` value is the repository's own action in the
/// self-repository form, or names a commit by its full hash.
fn pinned(value: &str) -> bool {
    let value = value.split_whitespace().next().unwrap_or_default();
    value.starts_with("$/")
        || value.rsplit_once('@').is_some_and(|(_, commit)| {
            commit.len() == 40
                && commit
                    .chars()
                    .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        })
}

/// The column of the key of the step's line at `index`, past a `- `.
fn key_column(lines: &[&str], index: usize) -> usize {
    lines.get(index).map_or(0, |line| {
        if line.trim_start().starts_with("- ") {
            indent(line) + 2
        } else {
            indent(line)
        }
    })
}

/// Returns whether the step whose `uses:` is at `index` states
/// `persist-credentials: false`.
fn keeps_no_credentials(lines: &[&str], index: usize) -> bool {
    let column = key_column(lines, index);
    lines
        .iter()
        .skip(index + 1)
        .take_while(|line| line.trim().is_empty() || indent(line) >= column)
        .any(|line| line.trim() == "persist-credentials: false")
}

/// The indexes of the lines of the script whose `run:` is on line `index`:
/// the value on the line, or the block below it.
fn script(lines: &[&str], index: usize) -> Vec<usize> {
    let line = lines.get(index).map_or("", |line| line.trim_start());
    let inline = line
        .strip_prefix("- ")
        .unwrap_or(line)
        .strip_prefix("run:")
        .map_or("", str::trim);
    if !(inline.is_empty() || inline.starts_with('|') || inline.starts_with('>')) {
        return vec![index];
    }
    let column = key_column(lines, index);
    lines
        .iter()
        .enumerate()
        .skip(index + 1)
        .take_while(|(_, line)| line.trim().is_empty() || indent(line) > column)
        .map(|(script, _)| script)
        .collect()
}

/// The lines of the block that opens at `start`, whose key is at `column`.
fn block<'t>(lines: &[&'t str], start: usize, column: usize) -> Vec<(usize, &'t str)> {
    lines
        .iter()
        .enumerate()
        .skip(start + 1)
        .take_while(|(_, line)| {
            line.trim().is_empty() || line.trim_start().starts_with('#') || indent(line) > column
        })
        .map(|(index, line)| (index, *line))
        .collect()
}

/// The jobs that a job's `needs` names, inline or one a line.
fn needs(body: &[(usize, &str)]) -> Vec<String> {
    let Some(position) = body
        .iter()
        .position(|(_, line)| line.trim_start().starts_with("needs:"))
    else {
        return Vec::new();
    };
    let inline = body
        .get(position)
        .and_then(|(_, line)| line.trim_start().strip_prefix("needs:"))
        .map_or("", str::trim);
    if inline.is_empty() {
        return body
            .iter()
            .skip(position + 1)
            .map_while(|(_, line)| line.trim_start().strip_prefix("- "))
            .map(|name| name.trim().to_owned())
            .collect();
    }
    inline
        .trim_matches(|c| c == '[' || c == ']')
        .split(',')
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{needs, pinned};

    #[test]
    fn a_use_is_pinned_by_its_full_commit_or_is_the_repository_s_own() {
        assert!(pinned(
            "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1"
        ));
        assert!(pinned("$/.github/actions/release-tool"));
        assert!(!pinned("./.github/actions/release-tool"));
        assert!(!pinned("actions/checkout@v7"));
        assert!(!pinned("actions/checkout@3d3c42e5"));
        assert!(!pinned(
            "actions/checkout@3D3C42E5AAC5BA805825DA76410C181273BA90B1"
        ));
    }

    #[test]
    fn needs_are_read_inline_and_one_a_line() {
        assert_eq!(
            needs(&[(0, "    needs: [plan, verify]")]),
            ["plan", "verify"]
        );
        assert_eq!(
            needs(&[(0, "    needs:"), (1, "      - plan"), (2, "    if: x")]),
            ["plan"]
        );
        assert_eq!(needs(&[(0, "    needs: plan")]), ["plan"]);
        assert_eq!(needs(&[]), Vec::<String>::new());
    }
}
