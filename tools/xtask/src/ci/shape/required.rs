// SPDX-License-Identifier: Apache-2.0
//! The steps whose failure is a verdict, held whole. A rule that refuses the
//! ways a failure is let through is beaten by the next way, and so is one
//! that reads which lines of a script still run; so the workflow that holds
//! `ci-ok` is held instead to [`REQUIRED`]: for each job that `ci-ok` waits
//! for, and for `ci-ok`, the steps that judge, or make what is judged with,
//! each by its name, its script line for line and its `env:`, exactly, in
//! their order. Nothing else stands in such a step: another line, another
//! value, a comment or an `echo` is a finding.
//!
//! - **Whole.** A held step states no key but `name`, `id`, `run` and `env`,
//!   so it carries no `if:`, no `working-directory`, no `shell`. A step of
//!   `ci-ok` on a condition is the finding of the rule of `ci-ok`.
//! - **What it runs under.** The workflow's own `env:` is
//!   [`WORKFLOW_ENV`], and its `defaults` give the one shell alone; a job of
//!   [`REQUIRED`] runs on [`RUNNER`], states no `env`, `defaults`,
//!   `container`, `services` or `strategy`, and has the `if:` that the plan's
//!   answer gives it. No script of the workflow writes to `GITHUB_PATH` or
//!   `GITHUB_ENV`, by which a step would give a later one its commands or
//!   its variables.
//! - **Nothing beside it.** A line of another step of the job that names one
//!   of its commands ([`NAMES`]) is a finding, so a second, hollow copy
//!   cannot stand beside the real one. A message in quotes names nothing.
//!
//! A limit, the one that remains: what an earlier step leaves on the machine
//! in any other way, a file it writes or the checkout it edits, is not read;
//! every step of these jobs is on a held path, which waits for its owners.

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use super::{Found, SHELL, shell};

pub use self::stated::{Held, NAMES, REQUIRED, RUNNER, WORKFLOW_ENV};

mod stated;

/// The keys that a held step may state; and those that other rules of the
/// shape hold everywhere (`continue-on-error` refused, `shell` the one
/// shell), which are their findings and not reported twice.
const KEYS: [&str; 4] = ["name", "id", "run", "env"];
const HELD_ELSEWHERE: [&str; 2] = ["continue-on-error", "shell"];

/// The keys that would change how a job of [`REQUIRED`] runs its steps.
pub(super) const JOB_KEYS: [&str; 5] = ["env", "defaults", "container", "services", "strategy"];

/// The variables by which a step gives later steps their commands or their
/// values.
const CARRIED: [&str; 2] = ["GITHUB_PATH", "GITHUB_ENV"];

/// Names a table of steps held whole, as its findings name it: the table
/// and the file that holds it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Table {
    /// The table's name.
    pub(super) name: &'static str,
    /// The file that holds it, from the root.
    pub(super) home: &'static str,
}

impl Table {
    /// The fix of every finding about a step the table holds.
    fn fix(self) -> String {
        format!(
            "Give the step exactly what `{}` of `{}` states for it: its name, its script line for line, and its `env:`, and nothing else.",
            self.name, self.home
        )
    }
}

/// The table of the workflow that holds `ci-ok`.
const STATED: Table = Table {
    name: "REQUIRED",
    home: "tools/xtask/src/ci/shape/required/stated.rs",
};

/// The rule over the workflow that holds `ci-ok`.
pub(super) fn required(found: &mut Found<'_>, document: &Value, jobs: &Map<String, Value>) {
    workflow(found, document);
    for (id, job) in jobs {
        carried(found, id, job);
    }
    for (id, held) in REQUIRED {
        let Some(job) = jobs.get(id) else {
            found.at(
                "jobs:",
                &format!("The workflow holds no job `{id}`, whose steps `REQUIRED` states"),
                &format!("Keep the job `{id}`, with each of its held steps."),
            );
            continue;
        };
        settings(found, id, job);
        let counted = steps(found, STATED, (id, job), held);
        named(found, id, job, &counted);
    }
}

/// The workflow's own `env:` and `defaults`.
fn workflow(found: &mut Found<'_>, document: &Value) {
    if !env_is(document.get("env"), &WORKFLOW_ENV) {
        found.at(
            "env:",
            "The workflow that holds `ci-ok` gives every step an `env:` other than the one the shape states, so its commands may read other values",
            "Give the workflow exactly the `env:` of `WORKFLOW_ENV` in `tools/xtask/src/ci/shape/required/stated.rs`.",
        );
    }
    // The shell's value is the rule of the workflow's default shell; here,
    // that `defaults` give nothing else.
    let beyond = document
        .get("defaults")
        .and_then(Value::as_object)
        .is_some_and(|defaults| {
            defaults.keys().any(|key| key != "run")
                || defaults
                    .get("run")
                    .and_then(Value::as_object)
                    .is_some_and(|run| run.keys().any(|key| key != "shell"))
        });
    if beyond {
        found.at(
            "defaults:",
            "The workflow that holds `ci-ok` gives its steps `defaults` beyond the one shell, so a held step may run elsewhere or otherwise",
            &format!("State `defaults:`, `run:`, `shell: {SHELL}`, and nothing else."),
        );
    }
}

/// A job's runner, its condition, and the keys that would change how it
/// runs its steps.
fn settings(found: &mut Found<'_>, id: &str, job: &Value) {
    let near = format!("  {id}:");
    if job.get("runs-on").and_then(Value::as_str) != Some(RUNNER) {
        found.at(&near, &format!("The job `{id}` does not run on `{RUNNER}`, so its held steps may run among other tools"), &format!("Give the job `runs-on: {RUNNER}`."));
    }
    for key in JOB_KEYS.iter().filter(|key| job.get(**key).is_some()) {
        found.at(
            &near,
            &format!("The job `{id}` states `{key}`, which changes how its held steps run"),
            &format!("Take `{key}` out of the job `{id}`."),
        );
    }
    let stated = job.get("if").and_then(Value::as_str).map(str::trim);
    let wanted = match id {
        "plan" => None,
        super::super::CHECK => return,
        other => Some(format!(
            "${{{{ contains(needs.plan.outputs.due, '{other}') }}}}"
        )),
    };
    if stated != wanted.as_deref() {
        found.at(
            &near,
            &format!("The job `{id}` runs on a condition other than the plan's, so a held step of it may not run"),
            &wanted.map_or_else(
                || format!("Give the job `{id}` no `if:`."),
                |wanted| format!("Give the job `{id}` the condition `if: {wanted}`."),
            ),
        );
    }
}

/// Finds each step that `table` holds of a job, by its name, after the one
/// before it, and holds it whole; returns the indices of the steps it found.
pub(super) fn steps(
    found: &mut Found<'_>,
    table: Table,
    (id, job): (&str, &Value),
    held: &[Held],
) -> BTreeSet<usize> {
    let fix = table.fix();
    let steps = job
        .get("steps")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let mut counted = BTreeSet::new();
    let mut from = 0;
    let mut before: Option<&str> = None;
    for wanted in held {
        let named = |step: &Value| step.get("name").and_then(Value::as_str) == Some(wanted.name);
        let at = steps
            .iter()
            .enumerate()
            .skip(from)
            .find(|(_, step)| named(step))
            .map(|(at, _)| at);
        if let Some(at) = at {
            counted.insert(at);
            from = at + 1;
            whole(
                found,
                table,
                (id, at),
                steps.get(at).unwrap_or(&Value::Null),
                wanted,
            );
        } else {
            let after =
                before.map_or_else(String::new, |name| format!(", after the step `{name}`,"));
            let what = format!(
                "The job `{id}` does not run the step `{}`{after} as `{}` states it, so a failure of it may not fail the run",
                wanted.name, table.name
            );
            match near(id, wanted, steps) {
                Some(step) => found.at_step(id, step, wanted.name, &what, &fix),
                None => found.at(&format!("  {id}:"), &what, &fix),
            }
        }
        before = Some(wanted.name);
    }
    counted
}

/// Holds one found step, the step at `at` of the job `id`, to its statement
/// in `table`: its keys, its script, its `env:`.
pub(super) fn whole(
    found: &mut Found<'_>,
    table: Table,
    (id, at): (&str, usize),
    step: &Value,
    wanted: &Held,
) {
    let name = wanted.name;
    let (fix, stated) = (table.fix(), table.name);
    let keys: Vec<&str> = step
        .as_object()
        .map_or_else(Vec::new, |map| map.keys().map(String::as_str).collect());
    for key in keys
        .iter()
        .filter(|key| !KEYS.contains(key) && !HELD_ELSEWHERE.contains(key))
    {
        if *key == "if" && id == super::super::CHECK {
            continue;
        }
        found.at_step(id, at, name, &format!("The step `{name}` of the job `{id}` states `{key}`, so it may not run as `{stated}` holds it"), &fix);
    }
    let script: Vec<&str> = step
        .get("run")
        .and_then(Value::as_str)
        .map_or_else(Vec::new, |run| {
            run.trim_end_matches('\n').split('\n').collect()
        });
    if script != wanted.script {
        found.at_step(id, at, name, &format!("The step `{name}` of the job `{id}` runs another script than the one `{stated}` states, so a failure of what it judges may not fail the run"), &fix);
    }
    if !env_is(step.get("env"), wanted.env) {
        found.at_step(id, at, name, &format!("The step `{name}` of the job `{id}` gives its script another `env:` than the one `{stated}` states, so its commands read other values"), &fix);
    }
}

/// Whether an `env:` holds exactly the pairs stated, each value a string.
pub(super) fn env_is(env: Option<&Value>, stated: &[(&str, &str)]) -> bool {
    let map = env.and_then(Value::as_object);
    let given: BTreeSet<(&str, Option<&str>)> = map.map_or_else(BTreeSet::new, |map| {
        map.iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect()
    });
    let wanted: BTreeSet<(&str, Option<&str>)> = stated
        .iter()
        .map(|(name, value)| (*name, Some(*value)))
        .collect();
    given == wanted && map.map_or(0, Map::len) == stated.len()
}

/// The step where a held step that is gone is nearest: one of its name out
/// of order, else the step whose line names one of its commands and shares
/// the most words with its script.
fn near(id: &str, wanted: &Held, steps: &[Value]) -> Option<usize> {
    if let Some(at) = steps
        .iter()
        .position(|step| step.get("name").and_then(Value::as_str) == Some(wanted.name))
    {
        return Some(at);
    }
    let words: Vec<String> = wanted
        .script
        .iter()
        .flat_map(|line| shell::words(line))
        .collect();
    let naming: Vec<&&[&str]> = names_of(id)
        .iter()
        .filter(|name| names_in(&words, name))
        .collect();
    steps
        .iter()
        .enumerate()
        .filter_map(|(at, step)| {
            let script = step.get("run").and_then(Value::as_str)?;
            let given: Vec<String> = shell::code(script)
                .into_iter()
                .flat_map(shell::words)
                .collect();
            naming
                .iter()
                .any(|name| names_in(&given, name))
                .then(|| (given.iter().filter(|word| words.contains(word)).count(), at))
        })
        .max_by_key(|(shared, at)| (*shared, std::cmp::Reverse(*at)))
        .map(|(_, at)| at)
}

/// The lines of a job's other steps that name one of its commands, each a
/// finding at its step.
fn named(found: &mut Found<'_>, id: &str, job: &Value, counted: &BTreeSet<usize>) {
    for (at, line) in code(job).filter(|(at, _)| !counted.contains(at)) {
        let words = shell::words(line);
        if let Some(name) = names_of(id).iter().find(|name| names_in(&words, name)) {
            let text = line.trim();
            found.at_step(
                id,
                at,
                text,
                &format!("A line of the job `{id}` names `{}` and is not in a step that `REQUIRED` holds: `{text}`", name.join(" ")),
                "Run the command only in its held step; take this line out.",
            );
        }
    }
}

/// The lines of a job's scripts that write to `GITHUB_PATH` or `GITHUB_ENV`.
fn carried(found: &mut Found<'_>, id: &str, job: &Value) {
    for (at, line) in code(job) {
        if let Some(variable) = CARRIED.iter().find(|variable| line.contains(**variable)) {
            found.at_step(
                id,
                at,
                line.trim(),
                &format!("A step of the job `{id}` names `{variable}`, by which it would give later steps their commands or their values"),
                &format!("Take the line out; a step of this workflow gives no later step anything through `{variable}`."),
            );
        }
    }
}

/// Every line of a job's scripts without its comment, with its step's index.
fn code(job: &Value) -> impl Iterator<Item = (usize, &str)> {
    job.get("steps")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .enumerate()
        .flat_map(|(at, step)| {
            let script = step.get("run").and_then(Value::as_str).unwrap_or_default();
            shell::code(script).into_iter().map(move |line| (at, line))
        })
}

/// The names of a job's commands, from [`NAMES`].
fn names_of(id: &str) -> &'static [&'static [&'static str]] {
    NAMES
        .iter()
        .find(|(job, _)| *job == id)
        .map_or(&[][..], |(_, names)| *names)
}

/// Whether `words` holds `name`'s words in a row; a word of `name` that ends
/// in `=` matches an assignment to that name, `=` or `+=`.
fn names_in(words: &[String], name: &[&str]) -> bool {
    words.windows(name.len()).any(|window| {
        window
            .iter()
            .zip(name)
            .all(|(word, part)| match part.strip_suffix('=') {
                Some(variable) => {
                    word.starts_with(part) || word.starts_with(&format!("{variable}+="))
                }
                None => word == part,
            })
    })
}

#[cfg(test)]
mod tests {
    use super::{REQUIRED, names_in};

    /// A command is named by its words in a row, and an assignment by its
    /// start.
    ///
    /// Scenario: lines of a step that is not held, each read as the words
    /// that say what it runs.
    ///
    /// Expected behavior:
    /// - `cargo xtask ci shape || true` names `ci shape`;
    /// - `strict+=(…)` and `strict=(…)` each name `strict=`;
    /// - `.betterleaksignore` does not name `betterleaks`;
    /// - a message in quotes names nothing;
    /// - seven jobs hold steps.
    #[test]
    fn a_name_is_its_words_in_a_row_and_an_assignment_by_its_start() {
        let words = |text: &str| super::shell::words(text);
        assert!(names_in(
            &words("cargo xtask ci shape || true"),
            &["ci", "shape"]
        ));
        assert!(names_in(&words("strict+=(--no-git)"), &["strict="]));
        assert!(names_in(&words("strict=(--no-git)"), &["strict="]));
        assert!(!names_in(
            &words("rm -f .betterleaksignore"),
            &["betterleaks"]
        ));
        assert!(!names_in(
            &words("echo \"`cargo xtask doctor` found\""),
            &["xtask", "doctor"]
        ));
        assert_eq!(REQUIRED.len(), 7);
    }
}
