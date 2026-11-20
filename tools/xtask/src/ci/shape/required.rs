// SPDX-License-Identifier: Apache-2.0
//! The commands whose failure is a verdict, held to the exact lines they are
//! admitted in. A rule that refuses the ways a failure is let through is
//! beaten by the next way; so the workflow that holds `ci-ok` is held
//! instead to [`REQUIRED`]: for each job that `ci-ok` waits for, and for
//! `ci-ok`, the exact lines its scripts must hold, in their order. Any other
//! form of such a command is a finding because its line is gone.
//!
//! - **Exact.** A required line counts only as written, so a command given
//!   another argument, another prefix (`!`, `echo`, `false &&`) or another
//!   ending (`|| true`, `&& true`, `&`) is its line gone.
//! - **At the top level.** It counts only where the script always runs it:
//!   not in a branch, a loop, a group, a function, a subshell or a command
//!   substitution that an earlier line opened, not in a here-document's
//!   body, and not after a line that changes how the step runs its commands
//!   (`set +e`, `set +o errexit`, `set +o pipefail`, a `trap`) or that ends
//!   it before (`exit`, `return`, `exec` at the top level). The one admitted
//!   compound is a top-level `if …; then` whose branch runs `exit 1`, as the
//!   scan, the audit, the check of the tool's hash and the plan's answer are;
//!   the judge's `|| status=$?`, kept to fail on later by `exit "$status"`,
//!   is the one other, by its exact line.
//! - **Never skipped.** A step counts only with no `if:` and no
//!   `working-directory`, and a job only with the `if:` that the plan's
//!   answer gives it (`ci-ok`'s own is held by the rule of `ci-ok`).
//! - **Nothing beside it.** A line of the job that names one of its
//!   commands ([`NAMES`]) and is not a counted required line is a finding,
//!   so a second, hollow copy cannot stand beside the real one. A message in
//!   quotes names nothing.
//!
//! A limit: what a command is, by the `PATH` it is found on, and what a
//! step's `env` gives a required line, are not read here.

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use super::Found;
use super::shell::{self, Line};

/// The plan of what the run is due, which the job `plan` prints.
const PLAN: &str = "target/debug/xtask ci plan --event \"$EVENT\" --ref \"$REF\" --base \"$BASE\" | tee -a \"$GITHUB_OUTPUT\" \"$GITHUB_STEP_SUMMARY\"";

/// The scanner's arguments, which its self-check and its scans are given.
const STRICT: &str = "strict=(--redact --ignore-gitleaks-allow --gitleaks-ignore-path \"$waivers\" --config .github/betterleaks.toml)";

/// The scan's self-check.
const CANARY: &str = "bash .github/secrets-canary.sh \"$RUNNER_TEMP/canary\" \"${strict[@]}\"";

/// The two scans, of the change's commits and of their messages.
const SCAN: &str = "if ! betterleaks git . \"${strict[@]}\" --log-opts=\"--diff-merges=first-parent $range\" || ! betterleaks dir \"$messages\" \"${strict[@]}\"; then";

/// Every stage over the whole workspace.
const VERIFY: &str = "cargo xtask verify --all --base \"$AGAINST\" | tee \"$RUNNER_TEMP/findings\"";

/// The tool that `plan` built, found where its artefact was fetched to.
const FOUND: &str = "found=$(find \"$RUNNER_TEMP/fetched\" -type f -name xtask)";

/// The check of that tool against the SHA-256 that `plan` took.
const HASH: &str = "if [ \"$(printf '%s\\n' \"$found\" | grep -c .)\" != 1 ] || ! echo \"$SHA256  $found\" | sha256sum --check --strict --quiet; then";

/// The checked tool, put where the judging lines run it.
const INSTALL: &str = "install -m 0755 \"$found\" \"$RUNNER_TEMP/judge\"";

/// The run's own list of jobs, which the verdict reads.
const JOBS: &str = "gh api --paginate \"repos/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID/attempts/$GITHUB_RUN_ATTEMPT/jobs?per_page=100\" --jq '.jobs[] | {name, conclusion}' | jq --slurp '{jobs: .}' > \"$RUNNER_TEMP/ci-ok/jobs.json\"";

/// The verdict, its status kept, then given as the step's own.
const VERDICT: &str = "\"$RUNNER_TEMP/judge\" ci verdict --due \"$DUE\" --jobs \"$RUNNER_TEMP/ci-ok/jobs.json\" > \"$RUNNER_TEMP/ci-ok/verdict.txt\" 2>&1 || status=$?";

/// For each job that `ci-ok` waits for, and for `ci-ok`, the exact lines its
/// scripts must hold, in this order, at the top level of steps that always
/// run: each a command whose failure is a verdict, or what such a command
/// is given.
pub const REQUIRED: [(&str, &[&str]); 5] = [
    ("plan", &[PLAN]),
    (
        "verify",
        &[
            "cargo xtask doctor",
            "cargo xtask ci shape",
            "zizmor --offline --config .github/zizmor.yml .",
            STRICT,
            CANARY,
            SCAN,
            VERIFY,
        ],
    ),
    (
        "advisories",
        &[
            "cargo deny --config deny.toml check advisories",
            "if ! pnpm --dir site audit; then",
        ],
    ),
    (
        "rules",
        &[
            FOUND,
            HASH,
            INSTALL,
            "gh api \"repos/$GITHUB_REPOSITORY/rules/branches/main\" > \"$RUNNER_TEMP/rules.json\"",
            "\"$RUNNER_TEMP/judge\" ci rules --rules \"$RUNNER_TEMP/rules.json\"",
        ],
    ),
    (
        "ci-ok",
        &[
            "if [ \"$PLAN\" != success ]; then",
            FOUND,
            HASH,
            INSTALL,
            JOBS,
            "status=0",
            VERDICT,
            "exit \"$status\"",
        ],
    ),
];

/// For each job of [`REQUIRED`], the words by which a line names one of its
/// commands, or what one is given: a word that ends in `=` names an
/// assignment to that name.
pub const NAMES: [(&str, &[&[&str]]); 5] = [
    ("plan", &[&["ci", "plan"]]),
    (
        "verify",
        &[
            &["xtask", "doctor"],
            &["ci", "shape"],
            &["zizmor"],
            &["strict="],
            &[".github/secrets-canary.sh"],
            &["betterleaks"],
            &["xtask", "verify"],
        ],
    ),
    ("advisories", &[&["cargo", "deny"], &["pnpm"]]),
    (
        "rules",
        &[
            &["found="],
            &["sha256sum"],
            &["$RUNNER_TEMP/judge"],
            &["$RUNNER_TEMP/rules.json"],
        ],
    ),
    (
        "ci-ok",
        &[
            &["found="],
            &["sha256sum"],
            &["$RUNNER_TEMP/judge"],
            &["$RUNNER_TEMP/ci-ok/jobs.json"],
            &["status="],
        ],
    ),
];

/// What the plan's answer gives a job of the run as its condition.
fn due(id: &str) -> String {
    format!("${{{{ contains(needs.plan.outputs.due, '{id}') }}}}")
}

/// One line of a job's scripts, where it is: its step, and its place in the
/// step's lines.
struct Placed {
    step: usize,
    line: Line,
    /// Whether the step and the lines before it let the line count.
    counts: bool,
}

/// The rule over the jobs of the workflow that holds `ci-ok`.
pub(super) fn required(found: &mut Found<'_>, jobs: &Map<String, Value>) {
    for (id, lines) in REQUIRED {
        let Some(job) = jobs.get(id) else {
            found.at(
                "jobs:",
                &format!("The workflow holds no job `{id}`, whose lines `REQUIRED` of `tools/xtask/src/ci/shape/required.rs` states"),
                &format!("Keep the job `{id}`, with each of its required lines."),
            );
            continue;
        };
        condition(found, id, job);
        let placed = placed(id, job);
        let counted = held(found, id, lines, &placed);
        named(found, id, lines, &placed, &counted);
    }
}

/// A job's condition: none for `plan`, the plan's answer for the jobs it
/// plans; `ci-ok`'s is held by the rule of `ci-ok`.
fn condition(found: &mut Found<'_>, id: &str, job: &Value) {
    let stated = job.get("if").and_then(Value::as_str);
    let wanted = match id {
        "plan" => None,
        super::super::CHECK => return,
        other => Some(due(other)),
    };
    if stated.map(str::trim) != wanted.as_deref() {
        found.at(
            &format!("  {id}:"),
            &format!("The job `{id}` runs on a condition other than the plan's, so a required line of it may not run"),
            &wanted.map_or_else(
                || format!("Give the job `{id}` no `if:`."),
                |wanted| format!("Give the job `{id}` the condition `if: {wanted}`."),
            ),
        );
    }
}

/// Every line of a job's scripts, in order, with whether it may count. A step
/// of `ci-ok` is held to run always by the rule of `ci-ok`, which reports its
/// condition; it is not reported twice.
fn placed(id: &str, job: &Value) -> Vec<Placed> {
    let steps = job.get("steps").and_then(Value::as_array);
    let mut all = Vec::new();
    for (index, step) in steps.into_iter().flatten().enumerate() {
        let unconditioned = id == super::super::CHECK || step.get("if").is_none();
        let runs_always = unconditioned && step.get("working-directory").is_none();
        let script = step.get("run").and_then(Value::as_str).unwrap_or_default();
        let mut ended = false;
        for line in shell::lines(script) {
            let counts = runs_always && line.top() && !ended;
            ended = ended || ends(&line);
            all.push(Placed {
                step: index,
                line,
                counts,
            });
        }
    }
    all
}

/// Whether a line changes how the step runs the lines after it, or ends it.
fn ends(line: &Line) -> bool {
    let words = shell::words(&line.text);
    let first = words.first().map(String::as_str);
    let set_off = first == Some("set")
        && (words
            .iter()
            .any(|word| word.starts_with('+') && word.contains('e'))
            || words.windows(2).any(|pair| {
                matches!(pair, [flag, option] if flag == "+o" && (option == "errexit" || option == "pipefail"))
            }));
    let leaves = line.top() && matches!(first, Some("exit" | "return" | "exec"));
    set_off || first == Some("trap") || leaves
}

/// Finds each required line of a job, in order, where it counts, and returns
/// where each was found.
fn held(found: &mut Found<'_>, id: &str, lines: &[&str], placed: &[Placed]) -> BTreeSet<usize> {
    let mut counted = BTreeSet::new();
    let mut from = 0;
    let mut before: Option<&str> = None;
    for wanted in lines {
        let at = placed
            .iter()
            .enumerate()
            .skip(from)
            .find(|(_, place)| place.counts && place.line.text == *wanted)
            .map(|(at, _)| at);
        if let Some(at) = at {
            counted.insert(at);
            from = at + 1;
            if wanted.starts_with("if ") && !branch_fails(placed, at) {
                let step = placed.get(at).map_or(0, |place| place.step);
                found.at_step(id, step, wanted, &format!("The branch of `{wanted}` in the job `{id}` does not run `exit 1`, so the failure it tests passes"), "Run `exit 1` in the branch, after what it prints.");
            }
        } else {
            let near = near(id, wanted, placed);
            let after = before.map_or_else(String::new, |line| format!(", after `{line}`"));
            let what = format!(
                "The job `{id}` does not run `{wanted}` at the top level of a step that always runs{after}, so the failure that line would give may not fail the run"
            );
            let fix = "Run that exact line, at the top level of a step with no `if:` and no `working-directory`, in the order that `REQUIRED` of `tools/xtask/src/ci/shape/required.rs` states.";
            match near {
                Some(step) => found.at_step(id, step, wanted, &what, fix),
                None => found.at(&format!("  {id}:"), &what, fix),
            }
        }
        before = Some(wanted);
    }
    counted
}

/// The step where a required line that is gone is nearest: the step that
/// holds it word for word where it does not count, else the step of the
/// line that names one of its commands and shares the most words with it.
fn near(id: &str, wanted: &str, placed: &[Placed]) -> Option<usize> {
    let wanted_words = shell::words(wanted);
    let naming: Vec<&&[&str]> = names_of(id)
        .iter()
        .filter(|name| names_in(&wanted_words, name))
        .collect();
    let shared = |place: &&Placed| {
        let words = shell::words(&place.line.text);
        words
            .iter()
            .filter(|word| wanted_words.contains(word))
            .count()
    };
    placed
        .iter()
        .find(|place| place.line.text == wanted)
        .or_else(|| {
            placed
                .iter()
                .filter(|place| {
                    let words = shell::words(&place.line.text);
                    naming.iter().any(|name| names_in(&words, name))
                })
                .max_by_key(|place| (shared(place), std::cmp::Reverse(place.step)))
        })
        .map(|place| place.step)
}

/// Whether the `if` of the line at `at` runs `exit 1` in its branch, at the
/// branch's own level, before an `else`, an `elif` or its `fi`.
fn branch_fails(placed: &[Placed], at: usize) -> bool {
    let Some(opening) = placed.get(at) else {
        return false;
    };
    let level = opening.line.depth + 1;
    placed
        .iter()
        .skip(at + 1)
        .take_while(|place| place.step == opening.step)
        .take_while(|place| {
            !(place.line.depth == level
                && (place.line.text == "fi"
                    || place.line.text == "else"
                    || place.line.text.starts_with("elif ")))
        })
        .any(|place| place.line.depth == level && place.line.text == "exit 1")
}

/// The lines of a job that name one of its commands and are not a counted
/// required line, each a finding at its step.
fn named(
    found: &mut Found<'_>,
    id: &str,
    lines: &[&str],
    placed: &[Placed],
    counted: &BTreeSet<usize>,
) {
    let held: BTreeSet<&str> = counted
        .iter()
        .filter_map(|at| placed.get(*at))
        .map(|place| place.line.text.as_str())
        .collect();
    for (at, place) in placed.iter().enumerate() {
        let text = place.line.text.as_str();
        // A required line that was never counted is the finding of `held`.
        if counted.contains(&at) || (lines.contains(&text) && !held.contains(text)) {
            continue;
        }
        let words = shell::words(text);
        if let Some(name) = names_of(id).iter().find(|name| names_in(&words, name)) {
            found.at_step(
                id,
                place.step,
                &place.line.text,
                &format!("A line of the job `{id}` names `{}` and is not a line that `REQUIRED` holds there: `{}`", name.join(" "), place.line.text),
                "Run the command only in its required line; take this line out.",
            );
        }
    }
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
        assert_eq!(REQUIRED.len(), 5);
    }
}
