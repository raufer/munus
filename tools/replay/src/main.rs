// SPDX-License-Identifier: Apache-2.0
//! `replay [--format text|json] <vector files or folders...>`: replays each vector against the
//! kernel's driver. A folder gives each of its `.jsonl` files, in the order of their names.
//!
//! In text, each failed vector is a finding on standard output and the summary is notes on
//! standard error; as JSON, one line on standard output. The exit is 0 when no vector failed,
//! 1 when one did, and 2 when a path cannot be read or the command line is not one it takes.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use replay::kernel::KernelDriver;
use replay::report::{self, Vector};
use serde_json::Value;

/// How the run is said.
enum Format {
    Text,
    Json,
}

#[expect(
    clippy::disallowed_methods,
    reason = "this program's report is its one output, and its notes and failure go to standard error"
)]
fn main() -> ExitCode {
    let mut out = std::io::stdout().lock();
    let mut err = std::io::stderr().lock();
    let written = match run() {
        Ok((format, vectors)) => {
            let code = if report::failed(&vectors) {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            };
            let printed = match format {
                Format::Text => vectors
                    .iter()
                    .filter_map(Vector::finding)
                    .try_for_each(|line| writeln!(out, "{line}"))
                    .and_then(|()| {
                        report::summary(&vectors)
                            .iter()
                            .try_for_each(|line| writeln!(err, "note: {line}"))
                    }),
                Format::Json => {
                    let all: Vec<Value> = vectors.iter().map(Vector::json).collect();
                    writeln!(out, "{}", Value::Array(all))
                }
            };
            printed.map(|()| code)
        }
        Err(failed) => writeln!(err, "tool `replay` failed: {failed}").map(|()| ExitCode::from(2)),
    };
    written.unwrap_or_else(|_| ExitCode::from(2))
}

/// Reads the command line and every vector, and replays each.
fn run() -> Result<(Format, Vec<Vector>), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let format = match args.iter().position(|arg| arg == "--format") {
        Some(at) => {
            let named = args.get(at + 1).cloned().unwrap_or_default();
            args.drain(at..(at + 2).min(args.len()));
            match named.as_str() {
                "text" => Format::Text,
                "json" => Format::Json,
                other => {
                    return Err(format!(
                        "`--format {other}` is no format this command gives. — fix: Give `--format text` or `--format json`."
                    ));
                }
            }
        }
        None => Format::Text,
    };
    if args.is_empty() || args.iter().any(|arg| arg.starts_with("--")) {
        return Err(format!(
            "the command line `{}` is not one this command takes. — fix: Give `[--format text|json]` and one or more vector files or folders.",
            args.join(" ")
        ));
    }
    let mut files = Vec::new();
    for arg in &args {
        files.extend(listed(Path::new(arg))?);
    }
    let mut driver = KernelDriver;
    files
        .iter()
        .map(|path| {
            let text = std::fs::read_to_string(path).map_err(|error| {
                format!(
                    "`{}` cannot be read: {error}. — fix: Give a vector file or a folder of them.",
                    path.display()
                )
            })?;
            Ok(report::file(&mut driver, &path.to_string_lossy(), &text))
        })
        .collect::<Result<Vec<_>, String>>()
        .map(|vectors| (format, vectors))
}

/// The vector files a path gives: the file itself, or each `.jsonl` file of a folder, by name.
fn listed(path: &Path) -> Result<Vec<PathBuf>, String> {
    if !path.is_dir() {
        return Ok(vec![path.to_path_buf()]);
    }
    let entries = std::fs::read_dir(path).map_err(|error| {
        format!(
            "`{}` cannot be read: {error}. — fix: Give a vector file or a folder of them.",
            path.display()
        )
    })?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|file| {
            file.extension()
                .is_some_and(|extension| extension == "jsonl")
        })
        .collect();
    files.sort();
    Ok(files)
}
