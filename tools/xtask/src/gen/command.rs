// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask gen`: runs every generator of [`GENERATORS`], one after the
//! other, each writing its files or refusing a change it judges a break; and
//! `cargo xtask gen --check`, which runs each with `--check` and writes
//! nothing. Findings go to standard output, and one note for each generator,
//! with the files it wrote, to standard error.

use std::io::{self, Write};
use std::time::Duration;

use crate::context::Context;
use crate::finding::Outcome;
use crate::r#gen::GENERATORS;
use crate::r#gen::report::{self, Against};
use crate::system::System;

/// Names what `gen` is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Write every generated file: `cargo xtask gen`.
    Write,
    /// Write nothing, and find each stale file: `cargo xtask gen --check`.
    Check,
}

/// Holds what became of one generator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    /// The generator, by its name ([`super::Generator::name`]).
    pub generator: String,
    /// How long it ran.
    pub took: Duration,
    /// How many findings it gave.
    pub findings: usize,
    /// How many tools failed in it.
    pub failures: usize,
    /// The files it wrote, from the root.
    pub wrote: Vec<String>,
}

/// Runs every generator in `mode`, and returns what they found, settled, and
/// what became of each.
#[must_use]
pub fn run(context: &Context, system: &dyn System, mode: Mode) -> (Outcome, Vec<Ran>) {
    let mut outcome = Outcome::default();
    let mut ran = Vec::new();
    for generator in GENERATORS {
        let started = system.now();
        let flags: &[&str] = match mode {
            Mode::Write => &[],
            Mode::Check => &["--check"],
        };
        let invocation = generator.invocation(context, flags);
        let (part, wrote) = match generator.tool().launch(system, &invocation) {
            Ok(output) => {
                report::outcome(generator, context, &invocation, &output, Against::Sources)
            }
            Err(failed) => (failed, Vec::new()),
        };
        ran.push(Ran {
            generator: generator.name(),
            took: system.now().saturating_duration_since(started),
            findings: part.findings.len(),
            failures: part.failures.len(),
            wrote,
        });
        outcome.absorb(part);
    }
    outcome.settle();
    (outcome, ran)
}

/// Writes to `err` one note for each generator and one for the whole run.
///
/// # Errors
///
/// Returns the error of a stream that cannot be written.
pub fn notes(ran: &[Ran], mode: Mode, took: Duration, err: &mut dyn Write) -> io::Result<()> {
    for one in ran {
        let wrote = match (mode, one.wrote.as_slice()) {
            (Mode::Check, _) => String::new(),
            (Mode::Write, []) if one.findings + one.failures == 0 => {
                " It wrote nothing: every file it generates was already what it writes.".to_owned()
            }
            (Mode::Write, []) => " It wrote nothing.".to_owned(),
            (Mode::Write, files) => format!(
                " It wrote {}.",
                files
                    .iter()
                    .map(|file| format!("`{file}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        writeln!(
            err,
            "note: `{}` ran in {:.2} s, with {} finding(s) and {} failed tool(s).{wrote}",
            one.generator,
            one.took.as_secs_f64(),
            one.findings,
            one.failures
        )?;
    }
    writeln!(
        err,
        "note: `gen` ran {} generator(s) in {:.2} s.",
        ran.len(),
        took.as_secs_f64()
    )
}

#[cfg(test)]
mod tests {
    use super::{Mode, Ran, notes};
    use std::time::Duration;

    fn ran(findings: usize, wrote: &[&str]) -> Ran {
        Ran {
            generator: "munus-wire".to_owned(),
            took: Duration::from_millis(1500),
            findings,
            failures: 0,
            wrote: wrote.iter().map(|file| (*file).to_owned()).collect(),
        }
    }

    fn written(ran: &[Ran], mode: Mode) -> String {
        let mut err = Vec::new();
        notes(ran, mode, Duration::from_secs(2), &mut err).unwrap_or_default();
        String::from_utf8_lossy(&err).into_owned()
    }

    /// A generator's note names the files it wrote, or says that it wrote none
    /// and why.
    ///
    /// Scenario: runs of `gen` of 2 seconds, each with one run of the generator
    /// `munus-wire` of 1.5 seconds and no failed tool: one that wrote two files
    /// of the wire with no finding; one that wrote nothing with no finding; one
    /// that wrote nothing with two findings; and one with `--check` and a
    /// finding.
    ///
    /// Expected behavior:
    /// - the run that wrote two files prints two notes, asserted whole and
    ///   nothing else: the generator's, which says it ran in 1.50 seconds with
    ///   0 findings and 0 failed tools and names both files it wrote; then the
    ///   note of `gen`, which says it ran 1 generator in 2.00 seconds;
    /// - the run with no finding that wrote nothing says that every file it
    ///   generates was already what it writes;
    /// - the run with two findings that wrote nothing says only that it wrote
    ///   nothing;
    /// - the run with `--check` ends its generator's note at its count of
    ///   failed tools, with nothing of what it wrote, and the note of `gen`
    ///   follows.
    #[test]
    fn a_note_names_the_files_a_generator_wrote_or_says_it_wrote_none() {
        assert_eq!(
            written(
                &[ran(0, &["crates/wire/a.json", "crates/wire/b.json"])],
                Mode::Write
            ),
            "note: `munus-wire` ran in 1.50 s, with 0 finding(s) and 0 failed tool(s). It wrote `crates/wire/a.json`, `crates/wire/b.json`.\nnote: `gen` ran 1 generator(s) in 2.00 s.\n"
        );
        assert!(
            written(&[ran(0, &[])], Mode::Write)
                .contains("It wrote nothing: every file it generates was already what it writes.")
        );
        assert!(
            written(&[ran(2, &[])], Mode::Write)
                .contains("with 2 finding(s) and 0 failed tool(s). It wrote nothing.\n")
        );
        assert!(
            written(&[ran(1, &[])], Mode::Check).contains("0 failed tool(s).\nnote: `gen` ran")
        );
    }
}
