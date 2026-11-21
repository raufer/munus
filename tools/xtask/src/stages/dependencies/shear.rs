// SPDX-License-Identifier: Apache-2.0
//! A dependency that only tests declare and nothing uses: `cargo shear
//! --offline`, at the version pinned in this crate's manifest, over the crates
//! the change affects.
//!
//! Each of cargo-shear's errors is a finding under its own code, such as
//! `shear/unused_dependency`, at the line its offset falls on, whatever the
//! section. Its warnings, an unlinked or empty file and an unused optional
//! dependency, are left out, as cargo-shear's own verdict leaves them, and
//! they name no file to place a finding on. On the section: cargo's own lint, `cargo::unused_dependencies`, never reads
//! `[dev-dependencies]`, and on this workspace it was seen silent on an unused
//! entry of `[dependencies]` too. One fault may then be two findings, where
//! cargo's lint also reports it, as it does an unused build dependency.

use serde_json::Value;

use crate::affected;
use crate::context::Context;
use crate::finding::{Code, Finding, Outcome, ToolFailure};
use crate::map::table::line_of;
use crate::stage::tool::{Tool, cargo, rust_decision};
use crate::stage::{Decision, Kind, Stage};
use crate::system::System;

/// A dependency that only tests declare and nothing uses.
#[derive(Clone, Copy, Debug)]
pub struct Shear;

impl Stage for Shear {
    fn name(&self) -> &'static str {
        "shear"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        rust_decision(context)
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let version = context.pin("cargo-shear").unwrap_or("its pinned version");
        let tool = Tool::new(
            "cargo-shear",
            &format!("Install it with `cargo install --locked cargo-shear --version {version}`."),
        );
        let chosen = affected::packages(&affected::scope(context), "");
        let mut args = vec!["shear", "--offline", "--format", "json"];
        args.extend(
            chosen
                .iter()
                .map(String::as_str)
                .filter(|arg| !arg.is_empty()),
        );
        let invocation = cargo(context, &args);
        let output = match tool.launch(system, &invocation) {
            Ok(output) => output,
            Err(failed) => return failed,
        };
        let reported = match reported(&output.stdout) {
            Ok(reported) => reported,
            Err(why) if output.succeeded() => {
                return Outcome::failed(ToolFailure::new(
                    "cargo-shear",
                    &format!("`cargo shear` printed what cannot be read: {why}"),
                    &format!("Run `{}` alone, and read its report.", invocation.shown()),
                ));
            }
            Err(_) => Vec::new(),
        };
        // A file that cannot be read costs the finding its line alone.
        let findings = reported
            .iter()
            .map(|found| {
                let text = system
                    .read(&context.root.join(&found.file))
                    .unwrap_or_default();
                found.finding(&text)
            })
            .collect();
        tool.judge(&invocation, &output, findings)
    }
}

/// Holds one finding of cargo-shear.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reported {
    /// Its code, such as `shear/unused_dependency`.
    pub code: String,
    /// What it says.
    pub message: String,
    /// What to do, as cargo-shear says it.
    pub help: String,
    /// Whether `cargo shear --fix` mends it.
    pub fixable: bool,
    /// The file, from the root.
    pub file: String,
    /// Where in the file, in bytes.
    pub offset: usize,
}

impl Reported {
    /// Returns the finding, at the line of `text` that its offset falls on.
    fn finding(&self, text: &str) -> Finding {
        let fix = if self.fixable {
            format!("{}; `cargo shear --fix` does it", self.help)
        } else {
            self.help.clone()
        };
        Finding::new(
            Code::foreign(&self.code),
            &self.file,
            line_of(text, self.offset),
            &self.message,
            &fix,
        )
    }
}

/// Returns the errors of what `cargo shear --format json` printed; none when
/// it printed nothing.
///
/// # Errors
///
/// Returns why, when the text is not cargo-shear's report.
pub fn reported(stdout: &str) -> Result<Vec<Reported>, String> {
    if stdout.trim().is_empty() {
        return Ok(Vec::new());
    }
    let report: Value =
        serde_json::from_str(stdout).map_err(|error| format!("no JSON: {error}"))?;
    let findings = report
        .get("findings")
        .and_then(Value::as_array)
        .ok_or("no `findings`")?;
    Ok(findings
        .iter()
        .filter(|found| found.get("severity").and_then(Value::as_str) == Some("error"))
        .map(|found| {
            let text = |key: &str| {
                found
                    .get(key)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            Reported {
                code: text("code"),
                message: text("message"),
                help: text("help"),
                fixable: found.get("fixable").and_then(Value::as_bool) == Some(true),
                file: text("file"),
                offset: found
                    .pointer("/location/offset")
                    .and_then(Value::as_u64)
                    .and_then(|offset| usize::try_from(offset).ok())
                    .unwrap_or_default(),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::reported;

    /// What cargo-shear 1.14.0 printed for an unused entry of
    /// `[dev-dependencies]` in `crates/cli/cli/Cargo.toml`, and for a file
    /// that no module names, cut to those two.
    const PRINTED: &str = r#"{
  "summary": { "errors": 1, "warnings": 0, "fixed": 0 },
  "findings": [
    {
      "code": "shear/unused_dependency",
      "severity": "error",
      "message": "unused dependency `rusqlite`",
      "file": "crates/cli/cli/Cargo.toml",
      "location": { "offset": 835, "length": 8 },
      "help": "remove this dependency",
      "fixable": true
    },
    {
      "code": "shear/unlinked_files",
      "severity": "warning",
      "message": "1 unlinked file in `xtask` src/planted/wrapped.rs",
      "help": "delete this file",
      "fixable": false
    }
  ]
}"#;

    /// Each finding of cargo-shear's report that the stage reads is read with
    /// its place.
    ///
    /// Scenario: the report that cargo-shear printed for an unused entry of the
    /// tests' dependencies of a crate of the command line, and for a file that
    /// no module names; and a line that is not JSON.
    ///
    /// Expected behavior:
    /// - one finding is read, and the unlinked file is not;
    /// - it is `shear/unused_dependency`, in that crate's manifest, at offset
    ///   835, and can be fixed by cargo-shear;
    /// - the line that is not JSON is refused.
    #[test]
    fn each_finding_of_the_report_is_read_with_its_place() {
        let found = reported(PRINTED).expect("cargo-shear's report");

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, "shear/unused_dependency");
        assert_eq!(found[0].file, "crates/cli/cli/Cargo.toml");
        assert_eq!(found[0].offset, 835);
        assert!(found[0].fixable);
        assert!(reported("warning: no JSON").is_err());
    }
}
