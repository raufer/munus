// SPDX-License-Identifier: Apache-2.0
//! What the stage `jscpd` reads of jscpd's JSON report, the clones it marks
//! new against the base, and of the files the change touches, the markers
//! that accept a copy in place.

use std::path::Path;

use serde_json::Value;

use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure, relative};

/// The id of every finding of the stage: jscpd's name, as it has no codes.
pub const LINT: Staged = Staged::Jscpd;

/// The name of jscpd's JSON report in the folder it is given.
pub const NAME: &str = "jscpd-report.json";

/// jscpd's marker that opens a copy it leaves out; `jscpd:ignore-end`
/// closes it. Here it carries its reason after a colon:
/// `// jscpd:ignore-start: <reason>`.
pub const MARKER: &str = "jscpd:ignore-start";

/// The fix of a new copy.
const FIX: &str = "Move the code to one place that both use. Where the copy is meant, mark it in place: `// jscpd:ignore-start: <reason>` on the line above it and `// jscpd:ignore-end` on the line below.";

/// Returns a finding for each clone the report marks new, on the side that
/// the change touches; `changed` holds the files jscpd read that the change
/// touches, and `base` names what the change is measured against.
#[must_use]
pub fn new_copies(text: &str, root: &Path, changed: &[&str], base: &str) -> Outcome {
    let report: Value = match serde_json::from_str(text) {
        Ok(report) => report,
        Err(error) => {
            return Outcome::failed(ToolFailure::new(
                "jscpd",
                &format!("Its report is not JSON: {error}"),
                &format!("Read `{NAME}` by hand, and run `cargo xtask verify` again."),
            ));
        }
    };
    let clones = report
        .get("duplicates")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let findings = clones
        .iter()
        .filter(|clone| clone.get("isNew").and_then(Value::as_bool) == Some(true))
        .map(|clone| {
            let side = |key: &str| Side::read(clone.get(key), root);
            let (first, second) = (side("firstFile"), side("secondFile"));
            let (here, there) = if changed.contains(&second.path.as_str())
                && !changed.contains(&first.path.as_str())
            {
                (second, first)
            } else {
                (first, second)
            };
            let lines = clone.get("lines").and_then(Value::as_u64).unwrap_or(0);
            Finding::new(
                LINT,
                &here.path,
                here.start,
                &format!(
                    "These {lines} lines are an exact copy of `{}` lines {} to {}, and the copy is new against `{base}`",
                    there.path, there.start, there.end
                ),
                FIX,
            )
        })
        .collect();
    Outcome::found(findings)
}

/// Holds one side of a clone: its file from the root and its lines.
struct Side {
    path: String,
    start: u32,
    end: u32,
}

impl Side {
    fn read(value: Option<&Value>, root: &Path) -> Self {
        let line = |key: &str| {
            value
                .and_then(|side| side.get(key))
                .and_then(Value::as_u64)
                .and_then(|line| u32::try_from(line).ok())
                .unwrap_or(1)
        };
        let name = value
            .and_then(|side| side.get("name"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        Self {
            path: relative(name, root),
            start: line("start"),
            end: line("end"),
        }
    }
}

/// Returns a finding for each marker in `text`, the file at `path`, that
/// accepts a copy and gives no reason.
#[must_use]
pub fn unreasoned(path: &str, text: &str) -> Vec<Finding> {
    text.lines()
        .zip(1_u32..)
        .filter_map(|(line, number)| {
            let (_, after) = line.split_once(MARKER)?;
            let reason = after
                .trim_start_matches([':', ' '])
                .trim_end_matches("*/")
                .trim();
            reason.is_empty().then(|| {
                Finding::new(
                    LINT,
                    path,
                    number,
                    "The marker accepts a copy and gives no reason",
                    "Write why the copy stays after the marker: `// jscpd:ignore-start: <reason>`.",
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{new_copies, unreasoned};
    use std::path::Path;

    /// What jscpd 5.4.3 wrote for a function copied from the tool's doctor
    /// into the wire, beside a clone the base already held; cut.
    const REPORT: &str = r#"{"duplicates":[
        {"firstFile":{"name":"/r/crates/wire/src/describe.rs","start":4,"end":11},"secondFile":{"name":"/r/crates/wire/src/entry.rs","start":4,"end":11},"isNew":false,"lines":8},
        {"firstFile":{"name":"/r/crates/wire/src/lib.rs","start":86,"end":102},"secondFile":{"name":"/r/tools/xtask/src/doctor.rs","start":351,"end":367},"isNew":true,"lines":17}
    ],"statistics":{}}"#;

    /// A new copy is a finding on its changed side, and a copy that the base
    /// held is not.
    ///
    /// Scenario: the report that jscpd wrote for a function of 17 lines copied
    /// from the tool's doctor into the wire's root, which the change touches,
    /// beside a copy of 8 lines between two files of the wire that the base
    /// already held.
    ///
    /// Expected behavior:
    /// - one finding is given;
    /// - it opens as a `[jscpd]` finding at line 86 of the wire's root, whose
    ///   message says that its 17 lines are an exact copy of lines 351 to 367
    ///   of `tools/xtask/src/doctor.rs`, and that the copy is new against
    ///   `main`.
    #[test]
    fn a_new_clone_is_a_finding_on_its_changed_side_and_an_old_one_is_not() {
        let changed = ["crates/wire/src/lib.rs"];

        let lines: Vec<String> = new_copies(REPORT, Path::new("/r"), &changed, "main")
            .findings
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("[jscpd] crates/wire/src/lib.rs:86: These 17 lines are an exact copy of `tools/xtask/src/doctor.rs` lines 351 to 367, and the copy is new against `main`."));
    }

    /// A marker of a meant copy without a reason is a finding, and one with a
    /// reason is not.
    ///
    /// Scenario: a file with a start marker that gives a reason, at line 1, and
    /// its end marker; a start marker with no reason, at line 4; and a start
    /// marker in a block comment whose reason is empty, at line 6.
    ///
    /// Expected behavior:
    /// - the findings are at lines 4 and 6, and no other.
    #[test]
    fn a_marker_without_a_reason_is_a_finding_and_one_with_a_reason_is_not() {
        let text = "// jscpd:ignore-start: the two hosts keep their own copy\nfn a() {}\n// jscpd:ignore-end\n// jscpd:ignore-start\nfn b() {}\n/* jscpd:ignore-start: */\n";

        let lines: Vec<u32> = unreasoned("a.rs", text)
            .iter()
            .map(|found| found.line)
            .collect();

        assert_eq!(lines, [4, 6]);
    }
}
