// SPDX-License-Identifier: Apache-2.0
//! Reads cargo's own lints on its standard error into findings: a heading,
//! then a `-->` line that names the manifest, and a note that names the lint,
//! such as `cargo::missing_lints_inheritance`, which is the finding's id.

use std::path::Path;

use crate::finding::{Code, Finding, relative};
use crate::stage::cargo_messages::place;

/// Returns a finding for each of cargo's own lints on `stderr`: a heading,
/// then a `-->` line that names the manifest.
///
/// Cargo names a lint in a note (`` `cargo::unused_dependencies` is set to
/// `deny` ``) on the first of its diagnostics in each manifest alone. A later
/// diagnostic without a note takes the id of the one with a note in the same
/// manifest whose heading has the same words outside backticks, since cargo
/// words every diagnostic of a lint alike, as in "unused dependency `…`". A
/// diagnostic that matches none keeps the id `cargo`, so that no lint's id is
/// given to another's.
#[must_use]
pub fn cargo_findings(stderr: &str, root: &Path) -> Vec<Finding> {
    let mut blocks = Vec::new();
    let mut block: Option<Block> = None;
    for line in stderr.lines() {
        let trimmed = line.trim_start();
        if let Some(heading) = line
            .strip_prefix("warning: ")
            .or_else(|| line.strip_prefix("error: "))
        {
            blocks.extend(block.take());
            block = Some(Block::new(heading));
        } else if let Some(open) = block.as_mut() {
            open.read(trimmed);
        }
    }
    blocks.extend(block);
    let named: Vec<(Option<String>, String, String)> = blocks
        .iter()
        .filter_map(|block| {
            let code = block.code.clone()?;
            Some((block.place.clone(), wording(&block.heading), code))
        })
        .collect();
    blocks
        .into_iter()
        .filter_map(|mut block| {
            if block.code.is_none() {
                let words = wording(&block.heading);
                block.code = named
                    .iter()
                    .find(|(place, other, _)| {
                        *other == words
                            && manifest(place.as_deref()) == manifest(block.place.as_deref())
                    })
                    .map(|(_, _, code)| code.clone());
            }
            block.finding(root)
        })
        .collect()
}

/// A heading's words outside backticks, each quoted name left empty.
fn wording(heading: &str) -> String {
    heading
        .split('`')
        .enumerate()
        .map(|(index, part)| if index % 2 == 0 { part } else { "" })
        .collect::<Vec<_>>()
        .join("`")
}

/// The manifest that a block's `-->` line names, without its line.
fn manifest(place: Option<&str>) -> Option<String> {
    place.map(|place| self::place(place).0)
}

/// One heading of cargo's and the lines under it.
struct Block {
    heading: String,
    place: Option<String>,
    code: Option<String>,
    help: Option<String>,
}

impl Block {
    fn new(heading: &str) -> Self {
        Self {
            heading: heading.to_owned(),
            place: None,
            code: None,
            help: None,
        }
    }

    fn read(&mut self, line: &str) {
        if let Some(place) = line.strip_prefix("--> ") {
            self.place.get_or_insert_with(|| place.trim().to_owned());
        } else if let Some(note) = line.strip_prefix("= note: `cargo::") {
            if let Some((name, _)) = note.split_once('`') {
                self.code.get_or_insert_with(|| format!("cargo::{name}"));
            }
        } else if let Some(help) = line.strip_prefix("help: ") {
            self.help.get_or_insert_with(|| help.to_owned());
        }
    }

    fn finding(self, root: &Path) -> Option<Finding> {
        let (path, line) = place(&self.place?);
        let fix = match self.help {
            Some(help) if help.ends_with(':') => format!(
                "{} the lines that `cargo check --workspace` shows under help",
                help.trim_end_matches(':')
            ),
            Some(help) => help,
            None => {
                "run `cargo check --workspace`, and follow cargo's help for this warning".to_owned()
            }
        };
        let id = self.code.as_deref().unwrap_or("cargo");
        Some(Finding::new(
            Code::foreign(id),
            &relative(&path, root),
            line,
            &self.heading,
            &fix,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::cargo_findings;
    use std::path::Path;

    const CARGO: &str = "warning: missing `[lints]` to inherit `[workspace.lints]`
 --> b/Cargo.toml
  = note: `cargo::missing_lints_inheritance` is set to `warn` by default
help: to inherit `workspace.lints, add:
  |
5 + [lints]
warning: `b` (manifest) generated 1 warning
    Checking a v0.0.0 (/r/a)
error: unused dependency `serde_json`
  --> /r/c/Cargo.toml:9:1
error: warnings are denied by `build.warnings` configuration
";

    /// Cargo's own lints become findings, and its summaries do not.
    ///
    /// Scenario: what cargo printed on standard error: a warning that a
    /// manifest lacks the `[lints]` that inherit the workspace's, whose note
    /// names `cargo::missing_lints_inheritance` and whose help shows the lines
    /// to add; a summary of warnings; a line of progress; an error of an unused
    /// dependency at line 9 of a manifest, which no note names; and the error
    /// that warnings are denied.
    ///
    /// Expected behavior:
    /// - the findings are, in order, the whole
    ///   `cargo::missing_lints_inheritance` finding at line 1 of
    ///   `b/Cargo.toml`, whose fix points at the lines that cargo's help shows,
    ///   and the whole `[cargo]` finding at line 9 of `c/Cargo.toml`, whose fix
    ///   says to follow cargo's help, and no other.
    #[test]
    fn cargo_s_own_lints_become_findings_and_its_summaries_do_not() {
        let findings = cargo_findings(CARGO, Path::new("/r"));

        assert_eq!(
            findings.iter().map(ToString::to_string).collect::<Vec<_>>(),
            [
                "[cargo::missing_lints_inheritance] b/Cargo.toml:1: Missing `[lints]` to inherit `[workspace.lints]`. — fix: To inherit `workspace.lints, add the lines that `cargo check --workspace` shows under help.",
                "[cargo] c/Cargo.toml:9: Unused dependency `serde_json`. — fix: Run `cargo check --workspace`, and follow cargo's help for this warning.",
            ]
        );
    }

    /// What cargo printed for two manifests whose dependencies by path nothing
    /// uses: it names the lint on the first diagnostic of each manifest alone.
    const UNUSED: &str = "error: unused dependency `alpha`
  --> three/Cargo.toml:10:1
   |
10 | alpha = { path = \"../alpha\" }
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
   = note: `cargo::unused_dependencies` is set to `deny` in `[lints]`
help: consider removing the dependency on `alpha`
error: unused dependency `beta`
  --> three/Cargo.toml:11:1
   |
help: consider removing the dependency on `beta`
error: unused dependency `gamma`
  --> three/Cargo.toml:12:1
   |
help: consider removing the dependency on `gamma`
error: could not finalize `three` (manifest) due to 3 previous errors
error: unused dependency `alpha`
  --> two/Cargo.toml:10:1
   |
   = note: `cargo::unused_dependencies` is set to `deny` in `[lints]`
help: consider removing the dependency on `alpha`
error: unused dependency `beta`
  --> two/Cargo.toml:11:1
   |
help: consider removing the dependency on `beta`
error: could not finalize `two` (manifest) due to 2 previous errors
";

    fn heads(stderr: &str) -> Vec<String> {
        cargo_findings(stderr, Path::new("/r"))
            .iter()
            .map(|finding| format!("[{}] {}:{}", finding.lint, finding.path, finding.line))
            .collect()
    }

    /// Every diagnostic of a lint in a manifest takes the id that its first one
    /// names.
    ///
    /// Scenario: what cargo printed for two manifests whose dependencies by
    /// path nothing uses: three diagnostics of the manifest `three` and two of
    /// the manifest `two`, where a note names `cargo::unused_dependencies` on
    /// the first diagnostic of each manifest alone, each manifest closed by its
    /// summary.
    ///
    /// Expected behavior:
    /// - the findings are the five diagnostics, each a
    ///   `cargo::unused_dependencies` finding at its own line, lines 10 to 12
    ///   of `three` and lines 10 and 11 of `two`, in that order.
    #[test]
    fn every_diagnostic_of_a_lint_in_a_manifest_takes_the_id_its_first_one_names() {
        assert_eq!(
            heads(UNUSED),
            [
                "[cargo::unused_dependencies] three/Cargo.toml:10",
                "[cargo::unused_dependencies] three/Cargo.toml:11",
                "[cargo::unused_dependencies] three/Cargo.toml:12",
                "[cargo::unused_dependencies] two/Cargo.toml:10",
                "[cargo::unused_dependencies] two/Cargo.toml:11",
            ]
        );
    }

    /// What cargo printed for one manifest with two lints of its own: a
    /// homepage that repeats the repository, and two binaries whose names are
    /// not kebab case, the second with no note.
    const TWO_LINTS: &str = "error: `package.homepage` is redundant with `package.repository`
 --> mixed/Cargo.toml:6:12
  |
6 | homepage = \"https://example.org/x\"
  |            ^^^^^^^^^^^^^^^^^^^^^^^
  |
  = note: `cargo::redundant_homepage` is set to `deny` in `[lints]`
help: consider removing `package.homepage`
error: binary `other_bin` should have a kebab-case name
   |
 1 | /r/target/.../other_bin
   |                ^^^^^^^^^
   |
   = note: `cargo::non_kebab_case_bins` is set to `deny` in `[lints]`
help: to change the binary name to `other-bin`, convert `bin.name`
  --> mixed/Cargo.toml:14:8
   |
14 - name = \"other_bin\"
14 + name = \"other-bin\"
error: binary `snake_bin` should have a kebab-case name
   |
 1 | /r/target/.../snake_bin
   |                ^^^^^^^^^
   |
help: to change the binary name to `snake-bin`, convert `bin.name`
  --> mixed/Cargo.toml:10:8
   |
10 - name = \"snake_bin\"
10 + name = \"snake-bin\"
error: could not parse `mixed` (manifest) due to 3 previous errors
";

    /// Two lints in one manifest keep their own ids.
    ///
    /// Scenario: what cargo printed for one manifest with two lints of its own:
    /// a homepage that repeats the repository, at line 6, whose note names
    /// `cargo::redundant_homepage`; and two binaries whose names are not kebab
    /// case, at lines 14 and 10, the first noted as
    /// `cargo::non_kebab_case_bins` and the second with no note.
    ///
    /// Expected behavior:
    /// - the findings are, in order, `cargo::redundant_homepage` at line 6, and
    ///   `cargo::non_kebab_case_bins` at line 14 and at line 10.
    #[test]
    fn two_lints_in_one_manifest_keep_their_own_ids() {
        assert_eq!(
            heads(TWO_LINTS),
            [
                "[cargo::redundant_homepage] mixed/Cargo.toml:6",
                "[cargo::non_kebab_case_bins] mixed/Cargo.toml:14",
                "[cargo::non_kebab_case_bins] mixed/Cargo.toml:10",
            ]
        );
    }

    /// A diagnostic whose lint no note names in its manifest keeps cargo's own
    /// id.
    ///
    /// Scenario: what cargo printed of three diagnostics: an unused dependency
    /// at line 10 of `three`, noted as `cargo::unused_dependencies`; a
    /// redundant homepage at line 6 of `three`, which no note names; and an
    /// unused dependency at line 11 of `two`, whose manifest holds no note.
    ///
    /// Expected behavior:
    /// - the findings are, in order, `cargo::unused_dependencies` at line 10 of
    ///   `three`, `[cargo]` at line 6 of `three`, and `[cargo]` at line 11 of
    ///   `two`.
    #[test]
    fn a_diagnostic_whose_lint_no_note_names_in_its_manifest_keeps_cargo_s_own_id() {
        let stderr = "error: unused dependency `alpha`
  --> three/Cargo.toml:10:1
   = note: `cargo::unused_dependencies` is set to `deny` in `[lints]`
error: `package.homepage` is redundant with `package.repository`
 --> three/Cargo.toml:6:12
error: unused dependency `beta`
  --> two/Cargo.toml:11:1
";

        assert_eq!(
            heads(stderr),
            [
                "[cargo::unused_dependencies] three/Cargo.toml:10",
                "[cargo] three/Cargo.toml:6",
                "[cargo] two/Cargo.toml:11",
            ]
        );
    }
}
