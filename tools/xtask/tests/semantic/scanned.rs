// SPDX-License-Identifier: Apache-2.0
//! A change judged by every rule, read from an answer of perch's scan in
//! the shapes its package writes: a read of a method, whose rules answer
//! under their own names how sure perch is that each holds, and a check,
//! whose `lint` names its rule and its break; and each issue the tool cannot
//! read refusing the whole answer.

use serde_json::Value;
use xtask::finding::Exit;

use super::{PERCH, holding, run};

/// What perch's scan prints for the change since `abc`, recorded field by
/// field from the records its package writes, never from a call: a read of
/// `f`, which holds `why` 20%, `doc` 20%, `bare` 60%, `edge` 25%, `past` 49%
/// and `under` 51% sure, and a check of `scenario` at line 12 of `t`, 93%
/// sure of a break.
const RECORDED: &str = r#"{
  "run": {"id": "r1", "status": "done", "revision": "abc", "model": "jev-1.14.0", "methods": 1, "rules": 7, "filters": [{"key": "type", "value": "lint"}]},
  "issues": [
    {
      "type": "read", "at": "2026-11-22T12:00:00.000Z", "id": "5a623390", "run_id": "r1",
      "root": "/r", "github": null, "revision": "abc", "method": "tools/a.rs::f",
      "path": "tools/a.rs", "name": "f", "line": 3, "end_line": 9, "hash": "h1", "risk": 0.4,
      "model": "jev-1.14.0", "answers_set": "0123456789abcdef",
      "answer_hashes": {"bare": "q1", "doc": "q2", "edge": "q5", "past": "q6", "under": "q7", "why": "q3"},
      "bare": 0.6, "doc": 0.2, "edge": 0.25, "past": 0.49, "under": 0.51, "why": 0.2,
      "callees": [], "callers": [], "metrics": {"risk_score": 0.4}, "file": {}
    },
    {
      "type": "checked", "at": "2026-11-22T12:00:01.000Z", "id": "2638fb16", "rule": "scenario",
      "rule_hash": "q4", "unit": "tools/b.rs::t", "method": "tools/b.rs::t",
      "path": "tools/b.rs", "name": "t", "line": 12, "end_line": 20,
      "text": "/// Expected behavior:", "hash": "h2", "revision": "abc",
      "said": "The scenario is the body's.", "broken": 0.93, "model": "jev-1.14.0",
      "lint": {"rule": "scenario", "broken": 0.93, "text": "The scenario is the body's.", "said": "The scenario is the body's."}
    }
  ],
  "usage": {"jev-1.14.0": {"requests": 4, "input": 1200, "output": 40, "billedNanos": 300000, "cost": 0.0003}}
}"#;

/// `doc`'s `min`, a map with two prefixes of the read's model: the longer
/// asks 90%, the shorter 75%, and no prefix 60%.
const BY_MODEL: &str = "  min:\n    default: 60\n    jev-1: 75\n    jev-1.14: 90\n";

/// The scan's command line, as the tool shows it.
const SCAN: &str = "node /r/.perch/node_modules/@lakeday/perch/bin/perch.mjs scan --since abc --filter type=lint --json --out /r/target/xtask/semantic/change";

/// One plant of the refusals' table: `doc`'s `min`, what is planted in the
/// recorded answer, and what the refusal says the issue lacks.
type Plant = (&'static str, fn(&mut Value), &'static str);

/// The tree of the seven rules the recorded answer names, with `doc`'s
/// `min` as given, each rule with a breach and a hold.
fn tree(doc: &str) -> Vec<(&'static str, String)> {
    let rule = |name: &str, min: &str| {
        format!(
            "- name: {name}\n  each: method\n  where: \"tools/**/*.rs\"\n{min}  gate: false\n  ensure: A comment says why.\n"
        )
    };
    let mut files = vec![
        (".perch/rules/bare.yaml", rule("bare", "")),
        (".perch/rules/doc.yaml", rule("doc", doc)),
        (".perch/rules/edge.yaml", rule("edge", "  min: 75\n")),
        (".perch/rules/past.yaml", rule("past", "")),
        (
            ".perch/rules/scenario.yaml",
            rule("scenario", "  min: 70\n"),
        ),
        (".perch/rules/under.yaml", rule("under", "")),
        (".perch/rules/why.yaml", rule("why", "  min: 70\n")),
    ];
    for (path, label, unit) in [
        (".perch/cases/bare/bad.toml", "breach", "bad"),
        (".perch/cases/bare/good.toml", "holds", "good"),
        (".perch/cases/doc/bad.toml", "breach", "bad"),
        (".perch/cases/doc/good.toml", "holds", "good"),
        (".perch/cases/edge/bad.toml", "breach", "bad"),
        (".perch/cases/edge/good.toml", "holds", "good"),
        (".perch/cases/past/bad.toml", "breach", "bad"),
        (".perch/cases/past/good.toml", "holds", "good"),
        (".perch/cases/under/bad.toml", "breach", "bad"),
        (".perch/cases/under/good.toml", "holds", "good"),
        (".perch/cases/scenario/bad.toml", "breach", "bad"),
        (".perch/cases/scenario/good.toml", "holds", "good"),
        (".perch/cases/why/bad.toml", "breach", "bad"),
        (".perch/cases/why/good.toml", "holds", "good"),
    ] {
        files.push((path, super::case(label, unit)));
    }
    files
}

/// The run of `cargo xtask semantic --base abc --format github` over the
/// tree with `doc`'s `min` as given, perch's scan answering `answer`, and
/// each run of perch.
fn scanned(doc: &str, answer: &str) -> (super::Run, Vec<String>) {
    let machine = holding(&tree(doc))
        .keyed()
        .answering(
            "diff --name-status",
            (0, "M\0tools/a.rs\0M\0tools/b.rs\0", ""),
        )
        .answering("ls-files", (0, "", ""))
        .answering(PERCH, (0, answer, ""));
    let ran = run("semantic --base abc --format github", &machine);
    (ran, machine.perch())
}

/// A scan's issues are read in both of perch's shapes, each rule's break past its floor.
///
/// Scenario: the rules `bare`, `past` and `under` with no `min`; `doc`,
/// whose `min` asks 90% of the models whose id starts `jev-1.14` and 75% of
/// those that start `jev-1`, two prefixes of the read's model; `edge` at
/// 75%; and `why` and `scenario` at 70%; the change since `abc` touching
/// `tools/a.rs` and `tools/b.rs`. Perch's scan answers as recorded: a read
/// of `f` that holds `why` 20% sure, `doc` 20%, `bare` 60%, `edge` 25%,
/// `past` 49% and `under` 51%, and a check of `scenario` 93% sure of a
/// break at line 12 of `t`. Perch raises a break strictly past its floor
/// (`issue.probability <= issue.floor` is passed over in its `issues`).
///
/// Expected behavior:
/// - `cargo xtask semantic --base abc --format github` exits 0 and prints
///   no line on standard output;
/// - its standard error holds the `::warning` of `past` at `tools/a.rs`
///   line 3, 51% sure, just past perch's own 50%, of `why` there, 80% sure,
///   and of `scenario` at `tools/b.rs` line 12, 93% sure, each whole, and
///   the note of three breaks and what perch billed;
/// - `doc` at 80%, under the 90% of the longer prefix, `edge` at 75%,
///   exactly its floor, `under` at 49%, just under perch's own 50%, and
///   `bare` at 40% give no line;
/// - perch runs once, the scan, and no case is judged.
#[test]
fn a_scan_s_issues_are_read_in_both_of_perch_s_shapes_each_rule_past_its_floor() {
    let (ran, perch) = scanned(BY_MODEL, RECORDED);

    assert_eq!(ran.exit, Exit::Clean, "{:?}", ran.err);
    assert_eq!(ran.out, Vec::<String>::new());
    let fix = "— fix: Read the rule in `.perch/rules/`, and mend the code; where it holds, say why on the pull request, so that it can become a labelled case.";
    assert_eq!(
        ran.err,
        [
            format!(
                "::warning file=tools/a.rs,line=3,title=past::Perch judges that `f` breaks the rule `past`, 51%25 sure. {fix}"
            ),
            format!(
                "::warning file=tools/a.rs,line=3,title=why::Perch judges that `f` breaks the rule `why`, 80%25 sure. {fix}"
            ),
            format!(
                "::warning file=tools/b.rs,line=12,title=scenario::Perch judges that `t` breaks the rule `scenario`, 93%25 sure. {fix}"
            ),
            "note: perch judged the change since `abc`: 3 break(s); 4 request(s) of `jev-1.14.0`, $0.0003.".to_owned(),
        ]
    );
    assert_eq!(
        perch,
        ["scan --since abc --filter type=lint --json --out /r/target/xtask/semantic/change"]
    );
}

/// An issue missing what a rule's break needs refuses the whole answer, never clean.
///
/// Scenario: the recorded answer with one plant at a time: the read's `line`
/// taken out; its answer of `why` written as text; the check's `lint`
/// without `broken`; the read's `why` and `past` at 90%, so that it holds no
/// break past a floor; and, unplanted, over a tree whose `doc` states its
/// `min` as a word. What varies is the plant and the words of the refusal.
///
/// Expected behavior:
/// - each run exits 2 and prints no line on standard output;
/// - its standard error holds one line, the tool line that names the issue
///   and what it lacks, whole, and no `::warning` of the issue it could
///   read.
#[test]
fn an_issue_missing_what_a_break_needs_refuses_the_whole_answer_and_never_reads_clean() {
    let cases: [Plant; 5] = [
        (
            BY_MODEL,
            |answer| {
                if let Some(read) = answer
                    .pointer_mut("/issues/0")
                    .and_then(Value::as_object_mut)
                {
                    read.remove("line");
                }
            },
            "issue 1 of 2 with no `path`, `line` or `name`",
        ),
        (
            BY_MODEL,
            |answer| {
                if let Some(why) = answer.pointer_mut("/issues/0/why") {
                    *why = Value::from("0.2");
                }
            },
            "issue 1 of 2 whose answer of the rule `why` is not a number",
        ),
        (
            BY_MODEL,
            |answer| {
                if let Some(lint) = answer
                    .pointer_mut("/issues/1/lint")
                    .and_then(Value::as_object_mut)
                {
                    lint.remove("broken");
                }
            },
            "issue 2 of 2 whose `lint` names no `rule` or no `broken`",
        ),
        (
            BY_MODEL,
            |answer| {
                for broken in ["/issues/0/why", "/issues/0/past"] {
                    if let Some(holds) = answer.pointer_mut(broken) {
                        *holds = Value::from(0.9);
                    }
                }
            },
            "issue 1 of 2 that holds no break of a rule of `.perch/rules/` past its floor",
        ),
        (
            "  min: high\n",
            |_| {},
            "issue 1 of 2 with an answer of the rule `doc`, whose `min` gives no floor for the read's model",
        ),
    ];
    for (doc, plant, lacking) in cases {
        let mut answer: Value = serde_json::from_str(RECORDED).unwrap_or_default();
        plant(&mut answer);

        let (ran, _) = scanned(doc, &answer.to_string());

        assert_eq!(ran.exit, Exit::ToolFailed, "{lacking}: {:?}", ran.err);
        assert_eq!(ran.out, Vec::<String>::new(), "{lacking}");
        assert_eq!(
            ran.err,
            [format!(
                "tool `perch` failed: Perch's answer lists {lacking}, so it is read as no answer and never as clean. — fix: Run `{SCAN}` alone, and read what it prints."
            )]
        );
    }
}
