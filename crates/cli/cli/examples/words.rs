// SPDX-License-Identifier: Apache-2.0
//! Writes `src/words.rs`, the words that `munus describe` answers, from the
//! specification's own table of words: the command tree's generator, for
//! `cargo xtask gen`.
//!
//! With no argument it writes the file when it is not what the table gives.
//! With `--check` it writes nothing, and names the file when it would. It
//! prints on standard output one line for each file it wrote or found,
//! `wrote <path>` or `stale <path>`, each path from the folder it runs in, and
//! exits 1 when it printed `stale`, else 0. It has no rule for a change, since
//! every word may change, so it holds no file against a base and takes no
//! `--base`. A command line it does not take, or a file it cannot read or
//! write, is one line on standard error and exit 2.

#[path = "../tests/cli/spec.rs"]
mod spec;

use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;

/// What the command line asks for.
enum Mode {
    /// Write the file.
    Write,
    /// Write nothing, and name the file if it is stale.
    Check,
}

#[expect(
    clippy::disallowed_methods,
    reason = "this command's report is read by `cargo xtask gen` and by a person, and its failure is one line on standard error"
)]
fn main() -> ExitCode {
    match run() {
        Ok((line, code)) => {
            let printed = line.map_or(Ok(()), |line| writeln!(std::io::stdout().lock(), "{line}"));
            if printed.is_ok() {
                code
            } else {
                ExitCode::from(2)
            }
        }
        Err(failed) => match writeln!(std::io::stderr().lock(), "error: {failed}") {
            Ok(()) | Err(_) => ExitCode::from(2),
        },
    }
}

/// Does what the command line asks, and returns the line to print, if any, and the exit.
fn run() -> Result<(Option<String>, ExitCode), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match args.as_slice() {
        [] => Mode::Write,
        [flag] if flag == "--check" => Mode::Check,
        _ => {
            return Err(format!(
                "the command line `{}` is not one this command takes: give nothing or `--check`; it holds no file against a base",
                args.join(" ")
            )
            .into());
        }
    };
    let text = std::fs::read_to_string(spec::path()).map_err(|error| {
        format!(
            "the specification `{}` cannot be read: {error}",
            spec::path().display()
        )
    })?;
    let written = spec::module(&spec::table(&text)?);
    let crate_folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let module = crate_folder.join("src/words.rs");
    let here = std::env::current_dir()?.canonicalize()?;
    let canonical = crate_folder.canonicalize()?;
    let shown = canonical
        .strip_prefix(&here)
        .unwrap_or(&canonical)
        .join("src/words.rs");
    let shown = shown.to_string_lossy().replace('\\', "/");
    let committed = match std::fs::read_to_string(&module) {
        Ok(committed) => Some(committed),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    if committed.as_deref() == Some(written.as_str()) {
        return Ok((None, ExitCode::SUCCESS));
    }
    match mode {
        Mode::Check => Ok((Some(format!("stale {shown}")), ExitCode::FAILURE)),
        Mode::Write => {
            std::fs::write(&module, written)?;
            Ok((Some(format!("wrote {shown}")), ExitCode::SUCCESS))
        }
    }
}
