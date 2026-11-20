// SPDX-License-Identifier: Apache-2.0
//! Reads the command line: `verify [--fast | --tests] [--all] [--base REF] [--format F]`,
//! `gen [--check] [--format F]` and `doctor [--release] [--format F]`, where `F` is
//! `text`, `json` or `github`; and `ci …`, which [`crate::ci::parse`] reads.

use crate::changed::Base;
use crate::ci;
use crate::doctor::Tools;
use crate::finding::ToolFailure;
use crate::r#gen::command::Mode;
use crate::render::Format;
use crate::stage::Scope;

/// Names what the command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Judge the change.
    Verify {
        /// Which stages to run.
        scope: Scope,
        /// How to render the findings.
        format: Format,
        /// What the change is measured against.
        base: Base,
        /// Whether every stage runs over the whole workspace, the change
        /// still measured against `base` for the stages that judge it so.
        all: bool,
    },
    /// Write every generated file, or, with `--check`, find each stale one.
    Gen {
        /// Whether to write or to check.
        mode: Mode,
        /// How to render the findings.
        format: Format,
    },
    /// Check the pinned tools: those that `verify` runs, or, with
    /// `--release`, those that the release alone runs.
    Doctor {
        /// How to render the findings.
        format: Format,
        /// Which tools to check.
        tools: Tools,
    },
    /// Answer what the workflow asks.
    Ci(ci::Ask),
}

/// The instruction that every refused command line gets.
const USAGE: &str = "Run `cargo xtask verify [--fast | --tests] [--all] [--base REF] [--format text|json|github]`, `cargo xtask gen [--check] [--format text|json|github]`, `cargo xtask doctor [--release] [--format text|json|github]` or `cargo xtask ci pins|plan|verdict …`.";

/// Reads the arguments that follow `cargo xtask`.
///
/// # Errors
///
/// Returns a [`ToolFailure`] of `xtask` that names the word it cannot read.
pub fn parse(args: &[String]) -> Result<Command, ToolFailure> {
    let Some((command, rest)) = args.split_first() else {
        return Err(refused("The command line names no command."));
    };
    if command == "ci" {
        return ci::parse(rest).map(Command::Ci);
    }
    let mut scope = None;
    let mut format = Format::Text;
    let mut base = Base::Default;
    let mut mode = Mode::Write;
    let mut tools = Tools::Verify;
    let mut all = false;
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--fast" | "--tests" if command == "verify" => {
                let asked = if word == "--fast" {
                    Scope::Lints
                } else {
                    Scope::Tests
                };
                if scope.is_some_and(|already| already != asked) {
                    return Err(refused("`--fast` and `--tests` exclude each other."));
                }
                scope = Some(asked);
            }
            "--check" if command == "gen" => mode = Mode::Check,
            "--release" if command == "doctor" => tools = Tools::Release,
            "--all" if command == "verify" => all = true,
            "--base" if command == "verify" => {
                base = match words.next() {
                    Some(name) if !name.is_empty() && !name.starts_with('-') => {
                        Base::Given(name.clone())
                    }
                    Some(_) | None => return Err(refused("`--base` is given no commit.")),
                };
            }
            "--format" => {
                format = match words.next().map(String::as_str) {
                    Some("text") => Format::Text,
                    Some("json") => Format::Json,
                    Some("github") => Format::Github,
                    Some(other) => {
                        return Err(refused(&format!("`--format {other}` names no format.")));
                    }
                    None => return Err(refused("`--format` is given no format.")),
                };
            }
            other => {
                return Err(refused(&format!(
                    "`{command}` takes no argument `{other}`."
                )));
            }
        }
    }
    match command.as_str() {
        "verify" => Ok(Command::Verify {
            scope: scope.unwrap_or(Scope::All),
            format,
            base,
            all,
        }),
        "gen" => Ok(Command::Gen { mode, format }),
        "doctor" => Ok(Command::Doctor { format, tools }),
        other => Err(refused(&format!(
            "`{other}` names no command of `cargo xtask`."
        ))),
    }
}

fn refused(message: &str) -> ToolFailure {
    ToolFailure::new("xtask", message, USAGE)
}

#[cfg(test)]
mod tests {
    use super::{Command, parse};
    use crate::changed::Base;
    use crate::doctor::Tools;
    use crate::r#gen::command::Mode;
    use crate::render::Format;
    use crate::stage::Scope;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    /// `verify` alone runs every stage the change affects, and prints text.
    ///
    /// Scenario: the command line `verify`, with no option.
    ///
    /// Expected behavior:
    /// - it is `verify` over every kind of stage, in text, against the default
    ///   base, and not `--all`.
    #[test]
    fn verify_alone_runs_every_stage_in_text() {
        assert_eq!(
            parse(&words("verify")),
            Ok(Command::Verify {
                scope: Scope::All,
                format: Format::Text,
                base: Base::Default,
                all: false,
            })
        );
    }

    /// The options choose the scope, the format, the base and the tools.
    ///
    /// Scenario: four command lines: `verify --fast --format json`;
    /// `verify --tests --base origin/main --format github`; `doctor`; and
    /// `doctor --release --format json`.
    ///
    /// Expected behavior:
    /// - the first is `verify` of the lints alone, as JSON, against the default
    ///   base;
    /// - the second is `verify` of the tests alone, for GitHub, against
    ///   `origin/main`;
    /// - `doctor` checks the tools of `verify`, in text;
    /// - `doctor --release` checks the tools of the release, as JSON.
    #[test]
    fn the_flags_choose_the_scope_and_the_format() {
        assert_eq!(
            parse(&words("verify --fast --format json")),
            Ok(Command::Verify {
                scope: Scope::Lints,
                format: Format::Json,
                base: Base::Default,
                all: false,
            })
        );
        assert_eq!(
            parse(&words("verify --tests --base origin/main --format github")),
            Ok(Command::Verify {
                scope: Scope::Tests,
                format: Format::Github,
                base: Base::Given("origin/main".to_owned()),
                all: false,
            })
        );
        assert_eq!(
            parse(&words("doctor")),
            Ok(Command::Doctor {
                format: Format::Text,
                tools: Tools::Verify,
            })
        );
        assert_eq!(
            parse(&words("doctor --release --format json")),
            Ok(Command::Doctor {
                format: Format::Json,
                tools: Tools::Release,
            })
        );
    }

    /// `gen` writes the generated files, and `gen --check` writes none.
    ///
    /// Scenario: two command lines: `gen`, and `gen --check --format json`.
    ///
    /// Expected behavior:
    /// - `gen` writes, in text;
    /// - `gen --check` checks, as JSON.
    #[test]
    fn gen_writes_and_gen_check_writes_nothing() {
        assert_eq!(
            parse(&words("gen")),
            Ok(Command::Gen {
                mode: Mode::Write,
                format: Format::Text
            })
        );
        assert_eq!(
            parse(&words("gen --check --format json")),
            Ok(Command::Gen {
                mode: Mode::Check,
                format: Format::Json
            })
        );
    }

    /// `--all` runs every stage of `verify`, and keeps the base it is given.
    ///
    /// Scenario: `verify --all --base main`, and `--all` given to `gen` and to
    /// `doctor`.
    ///
    /// Expected behavior:
    /// - the first is `verify` over every kind of stage, in text, against
    ///   `main`, with `--all`;
    /// - `gen --all` is refused;
    /// - `doctor --all` is refused.
    #[test]
    fn all_runs_every_stage_and_keeps_the_base() {
        assert_eq!(
            parse(&words("verify --all --base main")),
            Ok(Command::Verify {
                scope: Scope::All,
                format: Format::Text,
                base: Base::Given("main".to_owned()),
                all: true,
            })
        );
        assert!(parse(&words("gen --all")).is_err());
        assert!(parse(&words("doctor --all")).is_err());
    }

    /// A command line that cannot be read is refused, with the usage.
    ///
    /// Scenario: `verify --fast --tests`; an option given to a command that
    /// does not take it: `--fast` and `--check` to `doctor`, `--check` and
    /// `--release` to `verify`, `--fast`, `--release` and `--base` to `gen`,
    /// and `--base` to `doctor`; `--format` and `--base` with no value, and
    /// `--base` followed by another option; `--base` given an empty commit; a
    /// format that does not exist; a command that does not exist; and no word
    /// at all.
    ///
    /// Expected behavior:
    /// - `verify --fast --tests` is refused with
    ///   `` `--fast` and `--tests` exclude each other. ``, and a fix that opens
    ///   with ``Run `cargo xtask verify``;
    /// - each option given to a command that does not take it is refused;
    /// - `--format` with no value, `--base` with no value and `--base` followed
    ///   by an option are refused;
    /// - `--base` given an empty commit is refused with
    ///   `` `--base` is given no commit. ``;
    /// - the format `yaml`, the command `frob` and the empty line are refused.
    #[test]
    fn a_line_that_cannot_be_read_is_refused_with_the_usage() {
        let refused = parse(&words("verify --fast --tests")).expect_err("they exclude each other");
        assert_eq!(
            refused.message,
            "`--fast` and `--tests` exclude each other."
        );
        assert!(refused.fix.starts_with("Run `cargo xtask verify"));

        assert!(parse(&words("doctor --fast")).is_err());
        assert!(parse(&words("doctor --check")).is_err());
        assert!(parse(&words("verify --check")).is_err());
        assert!(parse(&words("gen --fast")).is_err());
        assert!(parse(&words("verify --release")).is_err());
        assert!(parse(&words("gen --release")).is_err());
        assert!(parse(&words("gen --base main")).is_err());
        assert!(parse(&words("verify --format")).is_err());
        assert!(parse(&words("verify --base")).is_err());
        assert!(parse(&words("verify --base --fast")).is_err());
        let empty = ["verify", "--all", "--base", ""].map(str::to_owned);
        assert_eq!(
            parse(&empty).map_err(|refused| refused.message),
            Err("`--base` is given no commit.".to_owned())
        );
        assert!(parse(&words("doctor --base main")).is_err());
        assert!(parse(&words("verify --format yaml")).is_err());
        assert!(parse(&words("frob")).is_err());
        assert!(parse(&[]).is_err());
    }
}
