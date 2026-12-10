// SPDX-License-Identifier: Apache-2.0
//! Writes each published shape's committed schema, `schemas/<name>.v<major>.json`, from its type, and the registry, `registry.v1.json`: the wire's generator, which `cargo xtask gen` runs.
//!
//! With no argument it writes a file only when a client written against the
//! committed one can read it, and refuses otherwise: it then writes nothing
//! and exits 1. A file not yet committed is written. With `--check` it writes
//! nothing, and names each file that it would rewrite or refuse. With
//! `--base <folder>` it writes nothing, and judges each file as it stands
//! against its copy at `<folder>/<path>`, where there is one, by the same
//! rules: so a file rewritten by hand after a break is refused too.
//!
//! It prints on standard output one line for each file it wrote or found,
//! `wrote <path>`, `stale <path>` or `break <path>: <how>`, each path from
//! the folder it runs in, and exits 1 when it printed `stale` or `break`. A
//! command line it does not take, or a file it cannot read, is one line on
//! standard error and exit 2.

#[path = "../tests/wire/compat.rs"]
mod compat;
#[path = "../tests/wire/derived.rs"]
mod derived;
#[path = "../tests/wire/registry.rs"]
mod registry;

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::Value;

/// How a change to a committed file is judged: each way it breaks an older client.
type Judge = fn(&Value, &Value) -> Vec<String>;

/// One file that the crate generates: where it is, as the lines show it, its
/// text as the types give it, and how a change to it is judged.
struct File {
    path: PathBuf,
    shown: String,
    text: String,
    judge: Judge,
}

/// What the command line asks for.
enum Mode {
    Write,
    Check,
    Base(PathBuf),
}

#[expect(
    clippy::disallowed_methods,
    reason = "this command's report is read by `cargo xtask gen` and by a person, and its failure is one line on standard error"
)]
fn main() -> ExitCode {
    let mut lines = Vec::new();
    let code = match run(&mut lines) {
        Ok(code) => code,
        Err(failed) => {
            let mut stderr = std::io::stderr().lock();
            return match writeln!(stderr, "error: {failed}") {
                Ok(()) | Err(_) => ExitCode::from(2),
            };
        }
    };
    let mut stdout = std::io::stdout().lock();
    for line in lines {
        if writeln!(stdout, "{line}").is_err() {
            return ExitCode::from(2);
        }
    }
    code
}

/// Does what the command line asks, puts each line to print in `lines`, and
/// returns the exit.
fn run(lines: &mut Vec<String>) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mode = mode(&std::env::args().skip(1).collect::<Vec<_>>())?;
    let files = files()?;
    match &mode {
        Mode::Write | Mode::Check => {
            let mut fresh = Vec::new();
            for file in &files {
                let breaks = match committed(&file.path)? {
                    Some(text) if text == file.text => continue,
                    Some(text) => judged(file, &text, &file.text),
                    None => Vec::new(),
                };
                if breaks.is_empty() {
                    lines.push(format!("stale {}", file.shown));
                    fresh.push(file);
                } else {
                    lines.extend(breaks);
                }
            }
            if matches!(mode, Mode::Write) {
                if lines.iter().all(|line| line.starts_with("stale ")) {
                    lines.clear();
                    for file in fresh {
                        std::fs::write(&file.path, &file.text)?;
                        lines.push(format!("wrote {}", file.shown));
                    }
                } else {
                    lines.retain(|line| line.starts_with("break "));
                }
            }
        }
        Mode::Base(folder) => {
            for file in &files {
                let Some(base) = committed(&folder.join(&file.shown))? else {
                    continue;
                };
                if let Err(error) = serde_json::from_str::<Value>(&base) {
                    return Err(format!(
                        "the copy of `{}` at the base is not JSON: {error}",
                        file.shown
                    )
                    .into());
                }
                match committed(&file.path)? {
                    Some(now) => lines.extend(judged(file, &base, &now)),
                    None => lines.push(format!(
                        "break {}: the file is removed, so a client that reads it finds nothing.",
                        file.shown
                    )),
                }
            }
        }
    }
    let found = lines.iter().any(|line| !line.starts_with("wrote "));
    Ok(if found {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// Reads the command line: nothing, `--check`, or `--base <folder>`.
fn mode(args: &[String]) -> Result<Mode, String> {
    match args {
        [] => Ok(Mode::Write),
        [flag] if flag == "--check" => Ok(Mode::Check),
        [flag, folder] if flag == "--base" => Ok(Mode::Base(PathBuf::from(folder))),
        _ => Err(format!(
            "the command line `{}` is not one this command takes: give nothing, `--check`, or `--base <folder>`",
            args.join(" ")
        )),
    }
}

/// Every file the crate generates, each shown from the folder this command
/// runs in.
fn files() -> Result<Vec<File>, Box<dyn std::error::Error>> {
    let crate_folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let here = std::env::current_dir()?.canonicalize()?;
    let canonical = crate_folder.canonicalize()?;
    let shown_folder = canonical.strip_prefix(&here).unwrap_or(&canonical);
    let mut wanted: Vec<(PathBuf, Value, Judge)> = Vec::new();
    for (name, major) in derived::NAMES {
        let schema = derived::schema(name).ok_or("a shape named in `NAMES` has no schema")?;
        let path = Path::new("schemas").join(derived::file(name, major));
        wanted.push((path, schema, compat::breaks));
    }
    wanted.push((
        PathBuf::from("registry.v1.json"),
        derived::registry(),
        registry::registry_breaks,
    ));
    wanted
        .into_iter()
        .map(|(path, value, judge)| {
            Ok(File {
                shown: shown_folder
                    .join(&path)
                    .to_string_lossy()
                    .replace('\\', "/"),
                path: crate_folder.join(path),
                text: derived::text(&value)?,
                judge,
            })
        })
        .collect()
}

/// The text of a file, or `None` when there is no file.
fn committed(path: &Path) -> Result<Option<String>, std::io::Error> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The `break` lines of `file` between its `older` and its `newer` text: each
/// way the newer breaks a client written against the older. A text that is
/// not JSON is a break, since the rules cannot judge it.
fn judged(file: &File, older: &str, newer: &str) -> Vec<String> {
    let parsed = |text: &str| serde_json::from_str::<Value>(text);
    let found = match (parsed(older), parsed(newer)) {
        (Ok(older), Ok(newer)) => (file.judge)(&older, &newer),
        (Err(error), _) => vec![format!(
            "the committed file is not JSON ({error}), so no change to it can be judged."
        )],
        (Ok(_), Err(error)) => vec![format!(
            "the file is not JSON ({error}), so no client can read it."
        )],
    };
    found
        .into_iter()
        .map(|line| format!("break {}: {line}", file.shown))
        .collect()
}
