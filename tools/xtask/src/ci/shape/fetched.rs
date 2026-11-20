// SPDX-License-Identifier: Apache-2.0
//! The rules of a job that fetches the tool that `plan` uploads, the judge
//! that `ci-ok` and `rules` run: what of a workflow's uploads is the tool,
//! which downloads fetch it, and how a job that fetches it must hold it. A
//! workflow's own artefacts, which are not the tool, are not held here.

use serde_json::{Map, Value};

use super::Found;
use crate::ci::{ARTEFACT, JUDGE};

/// The download of the run's artefacts.
const DOWNLOAD: &str = "actions/download-artifact@";

/// The upload of an artefact.
const UPLOAD: &str = "actions/upload-artifact@";

/// The tool's own name, the last part of the path an upload of it names.
const TOOL: &str = "xtask";

/// What a script that checks a fetched file runs.
const CHECK: &str = "sha256sum --check";

/// What a workflow uploads of the tool that `plan` builds: the names it may
/// be fetched by, and the jobs that upload it, whose outputs give its id.
pub(super) struct Uploaded {
    names: Vec<String>,
    jobs: Vec<String>,
}

impl Uploaded {
    /// Reads the uploads of `jobs`. An upload is the tool's when it is named
    /// `xtask`, or its path is the tool; its name is then one the tool is
    /// fetched by.
    pub(super) fn of(jobs: &Map<String, Value>) -> Self {
        let mut uploaded = Self {
            names: vec![ARTEFACT.to_owned()],
            jobs: Vec::new(),
        };
        for (id, job) in jobs {
            let steps = job.get("steps").and_then(Value::as_array);
            for step in steps.into_iter().flatten() {
                if !uses(step, UPLOAD) {
                    continue;
                }
                let name = step.pointer("/with/name").and_then(Value::as_str);
                let path = step
                    .pointer("/with/path")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let tool = name == Some(ARTEFACT)
                    || path
                        .lines()
                        .map(str::trim)
                        .any(|line| line == TOOL || line.ends_with(&format!("/{TOOL}")));
                if tool {
                    uploaded.jobs.push(id.clone());
                    if let Some(name) = name.filter(|name| *name != ARTEFACT) {
                        uploaded.names.push(name.to_owned());
                    }
                }
            }
        }
        uploaded
    }

    /// Returns whether a download fetches the tool: by a name or pattern
    /// that can match one of its names; by an id that the job that uploads
    /// it gives, or that names no job, in a workflow that uploads it; or
    /// every artefact of a run that holds it, this one or another's.
    fn fetched_by(&self, download: &Value) -> bool {
        let with = |key: &str| download.pointer(&format!("/with/{key}"));
        let other_run = with("run-id").is_some();
        let named = [with("name"), with("pattern")]
            .into_iter()
            .flatten()
            .map(|value| value.as_str().unwrap_or("*"))
            .collect::<Vec<_>>();
        if !named.is_empty() {
            return named
                .iter()
                .any(|pattern| self.names.iter().any(|name| could_be(pattern, name)));
        }
        let Some(ids) = with("artifact-ids") else {
            return other_run || !self.jobs.is_empty();
        };
        let ids = ids.as_str().unwrap_or_default();
        if self.jobs.is_empty() {
            return other_run;
        }
        !ids.contains("needs.")
            || self
                .jobs
                .iter()
                .any(|job| ids.contains(&format!("needs.{job}.")))
    }
}

/// Returns whether a step uses the action that `prefix` names.
fn uses(step: &Value, prefix: &str) -> bool {
    step.get("uses")
        .and_then(Value::as_str)
        .is_some_and(|uses| uses.starts_with(prefix))
}

/// Returns whether `pattern`, with each `${{ … }}` in it taken as any text
/// and `*` and `?` as globs, can read `word`, letters of either case alike.
/// A pattern with a glob this does not read (`[`, `{`, `!`) can read any
/// word.
pub(in crate::ci) fn could_be(pattern: &str, word: &str) -> bool {
    let mut glob = String::new();
    let mut rest = pattern;
    while let Some((head, tail)) = rest.split_once("${{") {
        glob.push_str(head);
        glob.push('*');
        rest = tail.split_once("}}").map_or("", |(_, after)| after);
    }
    glob.push_str(rest);
    if glob.contains(['[', '{', '!']) {
        return true;
    }
    let glob: Vec<char> = glob.to_lowercase().chars().collect();
    let word: Vec<char> = word.to_lowercase().chars().collect();
    let (mut g, mut w) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while w < word.len() {
        match glob.get(g) {
            Some('*') => {
                star = Some((g, w));
                g += 1;
            }
            Some(c) if *c == '?' || Some(c) == word.get(w) => {
                g += 1;
                w += 1;
            }
            _ => match star {
                Some((at, from)) => {
                    g = at + 1;
                    w = from + 1;
                    star = Some((at, from + 1));
                }
                None => return false,
            },
        }
    }
    glob.get(g..)
        .is_some_and(|tail| tail.iter().all(|c| *c == '*'))
}

/// The rules of a job that fetches the tool that `plan` uploads: by id,
/// checked before it runs, and with no token where it runs. A download of
/// anything else is not held here.
pub(super) fn fetched(found: &mut Found<'_>, id: &str, steps: &[Value], uploaded: &Uploaded) {
    let downloads: Vec<(usize, &Value)> = steps
        .iter()
        .enumerate()
        .filter(|(_, step)| uses(step, DOWNLOAD) && uploaded.fetched_by(step))
        .collect();
    let mut folders = Vec::new();
    for &(at, download) in &downloads {
        let by_id = download.pointer("/with/artifact-ids").is_some();
        let by_name =
            download.pointer("/with/name").is_some() || download.pointer("/with/pattern").is_some();
        if !by_id || by_name {
            found.at_step(id, at, DOWNLOAD, &format!("The job `{id}` fetches the run's artefacts by name, which code that the run executed could have written"), "Fetch by `artifact-ids`, the id that the job that made the artefact gives as an output.");
        }
        let folder = download
            .pointer("/with/path")
            .and_then(Value::as_str)
            .and_then(|path| path.rsplit('/').next())
            .unwrap_or_default()
            .to_owned();
        if !folder.is_empty() {
            folders.push(format!("/{folder}"));
        }
    }
    if downloads.is_empty() {
        return;
    }
    let scripts: Vec<(usize, &str, &Value)> = steps
        .iter()
        .enumerate()
        .filter_map(|(at, step)| {
            step.get("run")
                .and_then(Value::as_str)
                .map(|run| (at, run, step))
        })
        .collect();
    let checked = scripts
        .iter()
        .find(|(_, run, _)| run.contains(CHECK))
        .map(|&(at, _, _)| at);
    for &(at, run, step) in &scripts {
        let near = run.lines().next().unwrap_or_default().trim();
        let touches =
            folders.iter().any(|folder| run.contains(folder.as_str())) || run.contains(JUDGE);
        if !touches || run.contains(CHECK) {
            if touches && tokened(step) {
                found.at_step(id, at, near, &format!("A step of `{id}` that holds what it fetched also holds a token"), "Read the API in a step of its own, and run the fetched tool in a step with no token.");
            }
            continue;
        }
        if checked.is_none_or(|checked| checked > at) {
            found.at_step(id, at, near, &format!("The job `{id}` runs what it fetched before a step checks it with `{CHECK}`"), "Check the fetched file against the SHA-256 that the job that made it gives, before anything runs it.");
        }
        if tokened(step) {
            found.at_step(id, at, near, &format!("A step of `{id}` runs what it fetched with a token in its environment"), "Read the API in a step of its own, and run the fetched tool in a step with no token.");
        }
    }
}

/// Returns whether a step's environment holds a token.
fn tokened(step: &Value) -> bool {
    step.get("env")
        .and_then(Value::as_object)
        .is_some_and(|env| {
            env.iter().any(|(name, value)| {
                let text = value.as_str().unwrap_or_default();
                name.contains("TOKEN") || text.contains("github.token") || text.contains("secrets.")
            })
        })
}

#[cfg(test)]
mod tests {
    use super::could_be;

    /// A name or pattern could read a word by its globs, its expressions and
    /// either case.
    ///
    /// Scenario: pairs of a name or pattern and a word: `ci-ok` against itself,
    /// in capitals, as one expression, and as text with an expression in it;
    /// `xtask` against `x*`, `x?ask` and a brace glob; and pairs that cannot
    /// meet: a name whose text around its expression differs, a longer name, a
    /// glob of another prefix, and the empty pattern.
    ///
    /// Expected behavior:
    /// - `ci-ok`, `CI-OK`, `${{ matrix.check }}` and `ci-${{ matrix.check }}`
    ///   could each read `ci-ok`;
    /// - `x*`, `x?ask` and `{xtask,dist}` could each read `xtask`;
    /// - `Build ${{ matrix.target }}` and `ci-ok-later` could not read `ci-ok`;
    /// - `dist-*` and the empty pattern could not read `xtask`.
    #[test]
    fn a_name_could_be_a_word_by_its_globs_and_its_expressions() {
        assert!(could_be("ci-ok", "ci-ok"));
        assert!(could_be("CI-OK", "ci-ok"));
        assert!(could_be("${{ matrix.check }}", "ci-ok"));
        assert!(could_be("ci-${{ matrix.check }}", "ci-ok"));
        assert!(could_be("x*", "xtask"));
        assert!(could_be("x?ask", "xtask"));
        assert!(could_be("{xtask,dist}", "xtask"));
        assert!(!could_be("Build ${{ matrix.target }}", "ci-ok"));
        assert!(!could_be("ci-ok-later", "ci-ok"));
        assert!(!could_be("dist-*", "xtask"));
        assert!(!could_be("", "xtask"));
    }
}
