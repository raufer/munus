// SPDX-License-Identifier: Apache-2.0
//! `replay [--format text|json] [--passed FILE | --write FILE] <vector files or folders...>`:
//! replays each vector against the kernel's driver. A folder gives each of its `.jsonl` files,
//! in the order of their names.
//!
//! In text, each failed vector is a finding on standard output and the summary is notes on
//! standard error; as JSON, one line on standard output. With `--passed`, the run is held to
//! the file of the vectors that pass ([`replay::floor`]) and to the kit beside it, the folder
//! `vectors/`, and each breach of it is a finding too; with `--write`, that file is written with
//! every vector that passed and each name it held of a vector of the kit, and each name of no
//! vector of the kit that it drops is a note on standard error: `note: <what>` in text, one line
//! `{"note": "<what>"}` as JSON. `--write` takes only vectors of the kit. The exit is 0 when
//! no vector failed and nothing breached the file, 1 when one did, and 2 when a path cannot be
//! read or written, the kit's folder cannot be read, a vector to write is not the kit's, or the
//! command line is not one it takes. `--passed` too takes only vectors of the kit.
//!
//! `replay --walk FIRST[-LAST] --steps N --record FOLDER`, from the repository's root, walks the
//! reference model and the kernel from each seed ([`replay::walk`]), and writes each walk to the
//! folder as a vector that the command above replays. Each walk that differed is a finding, and
//! the seeds and the census are notes; the exit is 0 when none differed, 1 when one did, and 2
//! when the model cannot be run or the command line is not one it takes.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use replay::floor;
use replay::kernel::KernelDriver;
use replay::report::{self, Vector};
use serde_json::{Value, json};

/// How the run is said.
enum Format {
    Text,
    Json,
}

/// What the run does with the file of the vectors that pass.
enum Floor {
    /// Nothing.
    None,
    /// Holds the run to it.
    Passed(String),
    /// Writes it.
    Write(String),
}

/// The command line, read.
struct Command {
    format: Format,
    floor: Floor,
    paths: Vec<String>,
}

/// What a run gives: its format, its vectors, the breaches of the file and its notes.
struct Ran {
    format: Format,
    vectors: Vec<Vector>,
    breaches: Vec<String>,
    notes: Vec<String>,
}

#[expect(
    clippy::disallowed_methods,
    reason = "this program's report is its one output, and its notes and failure go to standard error"
)]
fn main() -> ExitCode {
    let mut out = std::io::stdout().lock();
    let mut err = std::io::stderr().lock();
    if std::env::args().any(|arg| arg == "--walk") {
        return walks(&mut out, &mut err);
    }
    let written = match run() {
        Ok(ran) => {
            let code = if floor::failed(&ran.vectors, &ran.breaches) {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            };
            let printed = match ran.format {
                Format::Text => ran
                    .vectors
                    .iter()
                    .filter_map(Vector::finding)
                    .chain(ran.breaches.iter().cloned())
                    .try_for_each(|line| writeln!(out, "{line}"))
                    .and_then(|()| {
                        report::summary(&ran.vectors)
                            .iter()
                            .chain(ran.notes.iter())
                            .try_for_each(|line| writeln!(err, "note: {line}"))
                    }),
                Format::Json => {
                    let all: Vec<Value> = ran.vectors.iter().map(Vector::json).collect();
                    writeln!(out, "{}", Value::Array(all)).and_then(|()| {
                        ran.notes
                            .iter()
                            .try_for_each(|line| writeln!(err, "{}", json!({ "note": line })))
                    })
                }
            };
            printed.map(|()| code)
        }
        Err(failed) => writeln!(err, "tool `replay` failed: {failed}").map(|()| ExitCode::from(2)),
    };
    written.unwrap_or_else(|_| ExitCode::from(2))
}

/// Walks the model and the kernel from the seeds the command line names, run from the
/// repository's root ([`replay::walk::run`]), and says what came of it: each walk that differed
/// a finding on `out`, the seeds and the census as notes on `err`.
fn walks(out: &mut impl std::io::Write, err: &mut impl std::io::Write) -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let asked = match replay::walk::run::Asked::read(&args) {
        Ok(asked) => asked,
        Err(refused) => {
            return writeln!(err, "tool `replay` failed: {refused}")
                .map_or_else(|_| ExitCode::from(2), |()| ExitCode::from(2));
        }
    };
    let ran = replay::walk::run::run(Path::new("."), &asked);
    let written = match &ran {
        Ok(said) => said
            .notes
            .first()
            .map_or(Ok(()), |seeds| writeln!(err, "note: {seeds}"))
            .and_then(|()| {
                said.findings
                    .iter()
                    .try_for_each(|line| writeln!(out, "{line}"))
            })
            .and_then(|()| {
                said.notes
                    .iter()
                    .skip(1)
                    .try_for_each(|line| writeln!(err, "note: {line}"))
            }),
        Err(fault) => writeln!(err, "tool `replay` failed: {}", fault.0),
    };
    written.map_or_else(
        |_| ExitCode::from(2),
        |()| ExitCode::from(replay::walk::run::exit(&ran)),
    )
}

/// Takes `<flag> <value>` out of `args`, where it is given.
fn take(args: &mut Vec<String>, flag: &str) -> Option<String> {
    let at = args.iter().position(|arg| arg == flag)?;
    let value = args.get(at + 1).cloned().unwrap_or_default();
    args.drain(at..(at + 2).min(args.len()));
    Some(value)
}

/// Reads the command line.
fn command() -> Result<Command, String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let format = match take(&mut args, "--format").as_deref() {
        None | Some("text") => Format::Text,
        Some("json") => Format::Json,
        Some(other) => {
            return Err(format!(
                "`--format {other}` is no format this command gives. — fix: Give `--format text` or `--format json`."
            ));
        }
    };
    let floor = match (take(&mut args, "--passed"), take(&mut args, "--write")) {
        (None, None) => Floor::None,
        (Some(file), None) if !file.is_empty() => Floor::Passed(file),
        (None, Some(file)) if !file.is_empty() => Floor::Write(file),
        (Some(_) | None, Some(_) | None) => {
            return Err(
                "`--passed` and `--write` each name one file, and are never given together. — fix: Give `--passed FILE` to hold the run to the file, or `--write FILE` to write it.".to_owned(),
            );
        }
    };
    if args.is_empty() || args.iter().any(|arg| arg.starts_with("--")) {
        return Err(format!(
            "the command line `{}` is not one this command takes. — fix: Give `[--format text|json] [--passed FILE | --write FILE]` and one or more vector files or folders.",
            args.join(" ")
        ));
    }
    Ok(Command {
        format,
        floor,
        paths: args,
    })
}

/// Reads the command line and every vector, replays each, and holds the run to the file of
/// the vectors that pass, or writes it.
fn run() -> Result<Ran, String> {
    let command = command()?;
    let mut files = Vec::new();
    for arg in &command.paths {
        files.extend(listed(Path::new(arg))?);
    }
    let mut driver = KernelDriver;
    let vectors = files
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
        .collect::<Result<Vec<_>, String>>()?;
    let (breaches, notes) = match &command.floor {
        Floor::None => (Vec::new(), Vec::new()),
        Floor::Passed(file) => {
            let kit = kit(file)?;
            let text = std::fs::read_to_string(file).map_err(|error| {
                format!(
                    "`{file}` cannot be read: {error}. — fix: Give the file of the vectors that pass, which `--write` makes."
                )
            })?;
            floor::outside("--passed", &vectors, &kit, &started()?)?;
            (floor::findings(file, &text, &vectors, &kit), Vec::new())
        }
        Floor::Write(file) => {
            let kit = kit(file)?;
            // A file not made yet names nothing, and is made.
            let text = std::fs::read_to_string(file).unwrap_or_default();
            let (written, notes) = floor::write(file, &text, &vectors, &kit, &started()?)?;
            std::fs::write(file, written).map_err(|error| {
                format!(
                    "`{file}` cannot be written: {error}. — fix: Give a file in a folder that can be written."
                )
            })?;
            (Vec::new(), notes)
        }
    };
    Ok(Ran {
        format: command.format,
        vectors,
        breaches,
        notes,
    })
}

/// The folder the run started in, which a relative path is read from.
fn started() -> Result<PathBuf, String> {
    std::env::current_dir().map_err(|error| {
        format!(
            "the folder the run started in cannot be read: {error}. — fix: Run the replayer from a folder that exists."
        )
    })
}

/// The kit beside the file of the vectors that pass at `file`: the folder `vectors/` and the name
/// of each of its vectors.
fn kit(file: &str) -> Result<floor::Kit, String> {
    let folder = floor::folder(file);
    if !Path::new(&folder).is_dir() {
        return Err(format!(
            "the kit's folder `{folder}`, beside `{file}`, is no folder. — fix: Give the file of the vectors that pass that sits beside the kit's folder `vectors/`, as `spec/passed.txt` sits beside `spec/vectors/`."
        ));
    }
    let names = listed(Path::new(&folder))?
        .iter()
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect();
    Ok(floor::Kit { folder, names })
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
