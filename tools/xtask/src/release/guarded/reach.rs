// SPDX-License-Identifier: Apache-2.0
//! What a stated job reads is stated too. A job of the release's workflow
//! that `stated.yml` states reads another job in two ways: by an expression
//! that names `needs.<job>` (its outputs, its result), and by downloading an
//! artefact that job uploads. Either way the other job chooses what the
//! stated one does: `plan`'s outputs are what `attest` signs, and what `build`
//! uploads is what `digests` sums. So the stage derives, from the workflow
//! itself, every job that a stated job reads, and the jobs those read, and
//! finds each that `stated.yml` does not state; the list is never kept by
//! hand. A download that names no artefact reads every job that uploads one,
//! and a publishing job names each artefact it downloads, so that it attaches
//! nothing another job put beside them.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::finding::Finding;
use crate::release::publishing::CHAIN;
use crate::release::workflows::{condition, conditions, spans};
use crate::release::{LINT, WORKFLOW, parsed};

/// The action that uploads an artefact, and the one that downloads.
const UPLOAD: &str = "actions/upload-artifact@";
const DOWNLOAD: &str = "actions/download-artifact@";

/// An artefact's name as the stage reads it: the text before any expression
/// or `*`, in lower case, and whether more may follow.
type Named = (String, bool);

/// Every string value of `value`, at any depth, its keys left out.
fn values(value: &Value) -> Vec<&str> {
    match value {
        Value::String(text) => vec![text.as_str()],
        Value::Array(items) => items.iter().flat_map(values).collect(),
        Value::Object(map) => map.values().flat_map(values).collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) => Vec::new(),
    }
}

/// The jobs an expression names through `needs`, in any case: `Some` of the
/// job's id for `needs.<id>` or `needs['<id>']`, and `None` where it reads
/// `needs` whole.
fn needed(expression: &str) -> Vec<Option<String>> {
    let mut found = Vec::new();
    let mut chars = expression.chars().peekable();
    let mut before = ' ';
    while let Some(c) = chars.next() {
        if c == '\'' {
            while let Some(inner) = chars.next() {
                if inner == '\'' && chars.next_if_eq(&'\'').is_none() {
                    break;
                }
            }
            before = '\'';
        } else if c.is_ascii_alphabetic() || c == '_' {
            let mut name = String::from(c);
            while let Some(next) =
                chars.next_if(|n| n.is_ascii_alphanumeric() || *n == '_' || *n == '-')
            {
                name.push(next);
            }
            if name.eq_ignore_ascii_case("needs") && before != '.' {
                while chars.next_if(|n| n.is_whitespace()).is_some() {}
                found.push(member(&mut chars));
            }
            before = 'a';
        } else if !c.is_whitespace() {
            before = c;
        }
    }
    found
}

/// The member that follows `needs`: an id after `.`, or a quoted id inside
/// `[…]`; `None` for anything else.
fn member(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<String> {
    if chars.next_if_eq(&'.').is_some() {
        while chars.next_if(|n| n.is_whitespace()).is_some() {}
        let mut id = String::new();
        while let Some(next) =
            chars.next_if(|n| n.is_ascii_alphanumeric() || *n == '_' || *n == '-')
        {
            id.push(next);
        }
        return (!id.is_empty()).then_some(id);
    }
    if chars.next_if_eq(&'[').is_some() {
        while chars.next_if(|n| n.is_whitespace()).is_some() {}
        let quote = chars.next_if(|n| *n == '\'' || *n == '"')?;
        let mut id = String::new();
        for next in chars.by_ref() {
            if next == quote {
                return Some(id);
            }
            id.push(next);
        }
    }
    None
}

/// An artefact's name as the stage reads it, cut at the first of `marks`:
/// what stands before it, in lower case, and whether anything was cut.
fn cut(text: &str, marks: &[char]) -> Named {
    let lower = text.to_ascii_lowercase();
    let at = lower.find("${{").into_iter().chain(lower.find(marks)).min();
    match at {
        None => (lower, false),
        Some(at) => (lower.get(..at).unwrap_or_default().to_owned(), true),
    }
}

/// An upload's or a download's `name`, cut at an expression.
fn named(text: &str) -> Named {
    cut(text, &[])
}

/// A download's `pattern`, cut at an expression or a glob's first mark.
fn globbed(text: &str) -> Named {
    cut(text, &['*', '?', '[', '{', '!'])
}

/// Whether two names may be the same artefact.
fn overlap((one, more): &Named, (other, also): &Named) -> bool {
    match (more, also) {
        (false, false) => one == other,
        (true, false) => other.starts_with(one.as_str()),
        (false, true) => one.starts_with(other.as_str()),
        (true, true) => one.starts_with(other.as_str()) || other.starts_with(one.as_str()),
    }
}

/// Whether a step uses the action that `prefix` names.
fn uses(step: &Value, prefix: &str) -> bool {
    step.get("uses")
        .and_then(Value::as_str)
        .is_some_and(|uses| uses.starts_with(prefix))
}

/// The names of the artefacts a job uploads; an upload that names none
/// uploads `artifact`.
fn uploads(job: &Value) -> Vec<Named> {
    parsed::steps(job)
        .iter()
        .filter(|step| uses(step, UPLOAD))
        .map(|step| {
            named(
                step.pointer("/with/name")
                    .and_then(Value::as_str)
                    .unwrap_or("artifact"),
            )
        })
        .collect()
}

/// The names of the artefacts a job downloads: by `name`, by `pattern`, or
/// every artefact where it names neither.
fn downloads(job: &Value) -> Vec<Named> {
    parsed::steps(job)
        .iter()
        .filter(|step| uses(step, DOWNLOAD))
        .map(|step| {
            let with = |key: &str| {
                step.pointer(&format!("/with/{key}"))
                    .and_then(Value::as_str)
            };
            with("name").map_or_else(
                || with("pattern").map_or((String::new(), true), globbed),
                named,
            )
        })
        .collect()
}

/// Each job that `job` reads, with how: by `needs` in an expression, or by
/// an artefact it downloads.
fn reads<'a>(job: &Value, jobs: &[(&'a str, &'a Value)]) -> Vec<(&'a str, &'static str)> {
    let mut expressions: Vec<&str> = values(job).into_iter().flat_map(spans).collect();
    expressions.extend(conditions(job).into_iter().flat_map(condition));
    let listed = parsed::names(job.get("needs"));
    let mut read = Vec::new();
    for named in expressions.iter().flat_map(|expression| needed(expression)) {
        for (id, _) in jobs {
            let hit = named.as_deref().map_or_else(
                || listed.contains(id),
                |named| named.eq_ignore_ascii_case(id),
            );
            if hit {
                read.push((*id, "its outputs"));
            }
        }
    }
    for wanted in downloads(job) {
        for (id, other) in jobs {
            if uploads(other).iter().any(|made| overlap(&wanted, made)) {
                read.push((*id, "an artefact it uploads"));
            }
        }
    }
    read
}

/// The finding of each job of the workflow's `text` that a stated job reads,
/// at any remove, and that `stated` does not name; and of each publishing job
/// that downloads every artefact.
#[must_use]
pub fn reach(text: &str, stated: &[String]) -> Vec<Finding> {
    let Ok(document) = parsed::document(text) else {
        return Vec::new();
    };
    let jobs = parsed::jobs(&document);
    let is_stated = |id: &str| stated.iter().any(|one| one == id);
    let mut reader: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
    let mut queue: Vec<&str> = jobs
        .iter()
        .map(|(id, _)| *id)
        .filter(|id| is_stated(id))
        .collect();
    let mut seen: Vec<&str> = queue.clone();
    // Breadth first, so that each job is said to be read by the nearest
    // stated job that reads it.
    let mut next = 0;
    while let Some(&id) = queue.get(next) {
        next += 1;
        let Some((_, job)) = jobs.iter().find(|(other, _)| *other == id) else {
            continue;
        };
        for (other, how) in reads(job, &jobs) {
            if !seen.contains(&other) {
                seen.push(other);
                queue.push(other);
                reader.insert(other, (id, how));
            }
        }
    }
    let mut found = Vec::new();
    for (id, _) in &jobs {
        if let Some((by, how)) = reader.get(id).filter(|_| !is_stated(id)) {
            found.push(Finding::new(
                LINT,
                WORKFLOW,
                parsed::line_of_job(text, id),
                &format!("The job `{id}` is read by `{by}`, through {how}, and `tools/xtask/src/release/guarded/stated.yml` does not state it: every job that a stated job reads is stated, since what it outputs or uploads chooses what the stated job does"),
                &format!("State `{id}` in `tools/xtask/src/release/guarded/stated.yml`, as the workflow holds it; or let `{by}` read nothing of it."),
            ));
        }
    }
    for (id, job) in &jobs {
        if CHAIN.contains(id)
            && downloads(job)
                .iter()
                .any(|(text, more)| text.is_empty() && *more)
        {
            found.push(Finding::new(
                LINT,
                WORKFLOW,
                parsed::line_of_job(text, id),
                &format!("The job `{id}` downloads every artefact of the run, or names one by an expression, and a publishing job names each artefact it downloads, so that it attaches nothing another job put beside them"),
                "Give each download of the job the `name`, or the `pattern`, of the artefacts it needs.",
            ));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::reach;

    /// The case's workflow: `plan` outputs what `attest` signs, `build`
    /// uploads what `digests` sums, `prove` only reads, and `publish-npm`
    /// downloads the platforms by their pattern.
    const JOBS: &str = "jobs:\n  plan:\n    steps:\n      - run: plan\n  build:\n    needs: plan\n    strategy:\n      matrix: ${{ fromJSON(needs.plan.outputs.platforms) }}\n    steps:\n      - uses: actions/upload-artifact@abc\n        with:\n          name: platform-${{ matrix.target }}\n  digests:\n    needs: [build]\n    steps:\n      - uses: actions/download-artifact@abc\n        with:\n          path: artefacts\n  attest:\n    needs: [plan, digests]\n    strategy:\n      matrix: ${{ fromJSON(needs.plan.outputs.bundles) }}\n  prove:\n    needs: [build]\n    steps:\n      - run: prove\n  publish-npm:\n    needs: [prove, attest]\n    steps:\n      - uses: actions/download-artifact@abc\n        with:\n          pattern: platform-*\n";

    /// The stated jobs of the case.
    fn stated() -> Vec<String> {
        ["plan", "build", "digests", "attest", "publish-npm"]
            .map(str::to_owned)
            .to_vec()
    }

    /// The messages of the findings of `text`, with `stated` as the stated
    /// jobs.
    fn said(text: &str, stated: &[String]) -> Vec<String> {
        reach(text, stated)
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    /// Every job a stated job reads, by an expression or an artefact, at any
    /// remove, is stated; a job that only gates by `needs` is not read; and a
    /// publishing job names what it downloads.
    ///
    /// Scenario: a workflow whose `plan` outputs what `attest` signs and what
    /// `build`'s matrix is, whose `build` uploads what `digests` downloads
    /// whole, whose `prove` only reads and runs before `publish-npm`, which
    /// downloads by a pattern; with `plan`, `build`, `digests`, `attest` and
    /// `publish-npm` stated. Then, each apart: `plan` not stated; `build` not
    /// stated; `prove` uploading an artefact of its own; `attest` reading
    /// `plan` by an index in capitals; and `publish-npm`'s download given no
    /// pattern. Last, `plan` not stated and itself reading the outputs of a
    /// job `prep`.
    ///
    /// Expected behavior:
    /// - the workflow gives no finding, `prove` being read by no stated job;
    /// - each change gives exactly one finding, whose message is, whole, the
    ///   one beside it in the table;
    /// - with `prep`, two findings: `plan` read by `attest`, and `prep`, at
    ///   the second remove, read by `plan`.
    #[test]
    fn every_job_a_stated_job_reads_is_stated() {
        assert_eq!(said(JOBS, &stated()), Vec::<String>::new());
        let without =
            |id: &str| -> Vec<String> { stated().into_iter().filter(|one| one != id).collect() };
        let read = |id: &str, by: &str, how: &str| {
            format!(
                "The job `{id}` is read by `{by}`, through {how}, and `tools/xtask/src/release/guarded/stated.yml` does not state it: every job that a stated job reads is stated, since what it outputs or uploads chooses what the stated job does."
            )
        };
        let cases = [
            (JOBS.to_owned(), without("plan"), read("plan", "attest", "its outputs")),
            (JOBS.to_owned(), without("build"), read("build", "digests", "an artefact it uploads")),
            (
                JOBS.replace("      - run: prove\n", "      - run: prove\n      - uses: actions/upload-artifact@abc\n        with:\n          name: forged\n"),
                stated(),
                read("prove", "digests", "an artefact it uploads"),
            ),
            (
                JOBS.replace("fromJSON(needs.plan.outputs.bundles)", "fromJSON(NEEDS['plan'].outputs.bundles)").replace("    needs: [plan, digests]\n", "    needs: [digests]\n"),
                without("plan"),
                read("plan", "attest", "its outputs"),
            ),
            (
                JOBS.replace("          pattern: platform-*\n", "          path: artefacts\n"),
                stated(),
                "The job `publish-npm` downloads every artefact of the run, or names one by an expression, and a publishing job names each artefact it downloads, so that it attaches nothing another job put beside them.".to_owned(),
            ),
        ];
        for (text, jobs, words) in cases {
            assert_eq!(said(&text, &jobs), std::slice::from_ref(&words), "{words}");
        }
        let farther = JOBS.replace(
            "  plan:\n    steps:\n      - run: plan\n",
            "  plan:\n    needs: prep\n    steps:\n      - run: plan ${{ needs.prep.outputs.list }}\n  prep:\n    steps:\n      - run: prep\n",
        );
        assert_eq!(
            said(&farther, &without("plan")),
            [
                read("plan", "attest", "its outputs"),
                read("prep", "plan", "its outputs")
            ]
        );
    }
}
