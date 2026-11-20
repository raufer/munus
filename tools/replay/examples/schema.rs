// SPDX-License-Identifier: Apache-2.0
//! Writes the committed schemas of a vector's line and of a read's answer,
//! `schemas/line.v1.json` and `schemas/answer.v1.json`, from the types of
//! `replay::form`: the tool's generator, for `cargo xtask gen`.
//!
//! With no argument it writes each file that is not what the types give. With
//! `--check` it writes nothing, and names each file that it would. It prints
//! on standard output one line for each file it wrote or found, `wrote <path>`
//! or `stale <path>`, each path from the folder it runs in, and exits 1 when
//! it printed `stale`, else 0. It holds no file against a base, and takes no
//! `--base`. A command line it does not take, or a file it cannot read or
//! write, is one line on standard error and exit 2.

use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;

#[expect(
    clippy::disallowed_methods,
    reason = "this command's report is read by `cargo xtask gen` and by a person, and its failure is one line on standard error"
)]
// jscpd:ignore-start: the contract of `cargo xtask gen` is written in each generator, since no crate imports another's example
fn main() -> ExitCode {
    match run() {
        Ok((lines, code)) => {
            let mut stdout = std::io::stdout().lock();
            if lines.iter().all(|line| writeln!(stdout, "{line}").is_ok()) {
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

/// Does what the command line asks, and returns the lines to print and the exit.
fn run() -> Result<(Vec<String>, ExitCode), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let check = match args.as_slice() {
        [] => false,
        [flag] if flag == "--check" => true,
        _ => {
            return Err(format!(
                "the command line `{}` is not one this command takes: give nothing or `--check`; it holds no file against a base",
                args.join(" ")
            )
            .into());
        }
    };
    // jscpd:ignore-end
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let here = std::env::current_dir()?.canonicalize()?;
    let canonical = folder.canonicalize()?;
    let shown_folder = canonical
        .strip_prefix(&here)
        .unwrap_or(&canonical)
        .to_path_buf();
    let mut lines = Vec::new();
    for (path, schema) in replay::form::schemas() {
        let mut text = serde_json::to_string_pretty(&schema)?;
        text.push('\n');
        let file = folder.join(path);
        // jscpd:ignore-start: the contract of `cargo xtask gen` is written in each generator, since no crate imports another's example
        let committed = match std::fs::read_to_string(&file) {
            Ok(committed) => Some(committed),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        // jscpd:ignore-end
        if committed.as_deref() == Some(text.as_str()) {
            continue;
        }
        let shown = shown_folder.join(path).to_string_lossy().replace('\\', "/");
        if check {
            lines.push(format!("stale {shown}"));
        } else {
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&file, text)?;
            lines.push(format!("wrote {shown}"));
        }
    }
    let code = if lines.iter().any(|line| line.starts_with("stale ")) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    };
    Ok((lines, code))
}
