// SPDX-License-Identifier: Apache-2.0
//! The files that a crate's source reads from outside its own folder, each a
//! file of that crate as much as its own: a change to one affects the crate
//! ([`crate::affected`]), so that its tests run.
//!
//! They are read from the source with ast-grep, the tree's one reader of
//! syntax, by the rules of [`RULES`]: an `include_str!`, `include_bytes!` or
//! `include!` of a path, or a module's `#[path]`, from the folder of the file
//! that holds it; and a
//! path joined to `env!("CARGO_MANIFEST_DIR")`, from the crate's folder,
//! which may name a folder, such as the kit's vectors, and then reads every
//! file under it. A path that is built otherwise, from a variable or with
//! `concat!`, is not seen; in a crate's tests `TEST-028` refuses the forms
//! that climb to the root without naming what they read, so that a test reads
//! outside its crate by a written path alone. When the source cannot be read, which crate reads a file is
//! unknown, and a change affects every crate: more than it needs, never less.

use serde_json::Value;

use crate::affected::owner;
use crate::context::{Context, Read, Reads};
use crate::system::{Invocation, Parser, System};

/// The rules that find a path that a crate's source reads.
pub const RULES: &str = r"id: reads-include
language: Rust
rule:
  kind: macro_invocation
  all:
    - has: { field: macro, regex: ^(include_str|include_bytes|include)$ }
    - has: { kind: token_tree, has: { kind: string_literal, pattern: $PATH } }
---
id: reads-module
language: Rust
rule:
  kind: attribute_item
  has:
    kind: attribute
    all:
      - has: { kind: identifier, regex: ^path$ }
      - has: { field: value, kind: string_literal, pattern: $PATH }
---
id: reads-folder
language: Rust
rule:
  kind: call_expression
  all:
    - has:
        field: function
        kind: field_expression
        all:
          - has: { field: field, regex: ^join$ }
          - has: { field: value, stopBy: end, kind: macro_invocation, regex: CARGO_MANIFEST_DIR }
    - has: { field: arguments, has: { kind: string_literal, pattern: $PATH } }
";

/// Reads, from every crate's source, the files that it reads from outside
/// its own folder.
#[must_use]
pub fn read(context: &Context, system: &dyn System) -> Reads {
    let mut folders: Vec<String> = context
        .packages
        .iter()
        .filter_map(|package| package.manifest.strip_suffix("Cargo.toml"))
        .map(|folder| {
            let folder = folder.trim_end_matches('/');
            if folder.is_empty() { "." } else { folder }.to_owned()
        })
        .collect();
    folders.sort();
    folders.dedup();
    let mut args = vec!["--inline-rules", RULES, "--json=stream", "--"];
    args.extend(folders.iter().map(String::as_str));
    let invocation = Invocation::parser(Parser::Scan, &context.home, &args, &context.root);
    match system.run(&invocation) {
        Ok(output) if output.succeeded() => Reads::Known(reads(context, &output.stdout)),
        Ok(output) => Reads::Unknown(format!(
            "`ast-grep scan` could not read the crates' sources, so which crate reads a changed file is unknown: {}",
            output.last_words()
        )),
        Err(_) => Reads::Unknown(
            "`ast-grep` could not start, so which crate reads a changed file is unknown."
                .to_owned(),
        ),
    }
}

/// Returns each file outside its crate's folder that a match of [`RULES`]
/// in `stdout` names, with the crate, sorted and without repeats.
#[must_use]
pub fn reads(context: &Context, stdout: &str) -> Vec<Read> {
    let mut found: Vec<Read> = stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|found| {
            let text = |at: &str| found.pointer(at).and_then(Value::as_str);
            let file = text("/file")?.trim_start_matches("./");
            let named = literal(text("/metaVariables/single/PATH/text")?)?;
            let package = owner(&context.packages, file)?;
            let folder = package
                .manifest
                .strip_suffix("Cargo.toml")?
                .trim_end_matches('/');
            let from = match text("/ruleId")? {
                "reads-include" | "reads-module" => {
                    file.rsplit_once('/').map_or("", |(folder, _)| folder)
                }
                _ => folder,
            };
            if named.starts_with('/') {
                return None;
            }
            let path = joined(from, &named);
            let inside = !folder.is_empty() && path.starts_with(&format!("{folder}/"));
            (!inside && !path.starts_with("..")).then(|| Read {
                path,
                package: package.name.clone(),
            })
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

/// The text of a string literal, `"…"` or `r#"…"#`; `None` for one that
/// holds an escape, which names no path a reader can follow.
fn literal(text: &str) -> Option<String> {
    let inner = if let Some(raw) = text.strip_prefix('r') {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        let fence = "#".repeat(hashes);
        raw.strip_prefix(&fence)?
            .strip_prefix('"')?
            .strip_suffix(&fence)?
            .strip_suffix('"')?
    } else {
        let inner = text.strip_prefix('"')?.strip_suffix('"')?;
        if inner.contains('\\') {
            return None;
        }
        inner
    };
    Some(inner.to_owned())
}

/// Returns `file` as found from `folder`, from the root, with each `.` and
/// `..` of the path taken up.
#[must_use]
pub fn joined(folder: &str, file: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in folder.split('/').chain(file.split('/')) {
        if part == ".." && parts.last().is_some_and(|last| *last != "..") {
            parts.pop();
        } else if !part.is_empty() && part != "." {
            parts.push(part);
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::{Read, joined, literal, reads};
    use crate::context::Context;

    /// The tool and the kernel, as `cargo metadata --no-deps` describes them.
    fn context() -> Context {
        let metadata = r#"{"packages":[
            {"name":"xtask","manifest_path":"/r/tools/xtask/Cargo.toml"},
            {"name":"kernel","manifest_path":"/r/crates/kernel/Cargo.toml"}],
            "workspace_root":"/r","target_directory":"/r/target"}"#;
        Context::from_metadata(metadata, "cargo").unwrap_or_else(|why| panic!("{why}"))
    }

    /// What ast-grep printed with [`super::RULES`] over the tree's crates, one
    /// match of each form, cut to the fields read.
    const SCANNED: &str = r##"{"file":"tools/xtask/src/map/table.rs","metaVariables":{"single":{"PATH":{"text":"\"../../../../crates/map.toml\""}}},"ruleId":"reads-include"}
{"file":"tools/xtask/tests/verify/kernel.rs","metaVariables":{"single":{"PATH":{"text":"\"../../../../crates/kernel/src/lib.rs\""}}},"ruleId":"reads-include"}
{"file":"tools/xtask/tests/verify/selection/pytest.rs","metaVariables":{"single":{"PATH":{"text":"\"../cases/pytest/synopsis-scan.txt\""}}},"ruleId":"reads-include"}
{"file":"crates/kernel/tests/spec.rs","metaVariables":{"single":{"PATH":{"text":"r#\"../../docs/spec/kernel.md\"#"}}},"ruleId":"reads-folder"}
{"file":"crates/kernel/src/lib.rs","metaVariables":{"single":{"PATH":{"text":"\"../../../../../etc/passwd\""}}},"ruleId":"reads-include"}
{"file":"crates/kernel/src/x.rs","metaVariables":{"single":{"PATH":{"text":"\"a\\\"b\""}}},"ruleId":"reads-include"}
{"file":"crates/kernel/tests/walk/laws.rs","metaVariables":{"single":{"PATH":{"text":"\"../../../../tools/xtask/tests/verify/fake.rs\""}}},"ruleId":"reads-module"}
"##;

    /// A file that a crate's source reads from outside its folder is the
    /// crate's, and one inside it is not.
    ///
    /// Scenario: a workspace of the tool `xtask` and `kernel`, and what
    /// ast-grep finds of each form: three includes by `xtask`, of
    /// `crates/map.toml`, of a source file of `kernel` and of a recorded case
    /// inside its own folder; a path that `kernel` joins to its folder,
    /// `docs/spec/kernel.md`; an include by `kernel` that climbs out of the
    /// root; an include by `kernel` of a literal that holds an escape; and a
    /// module of `kernel`'s tests whose `#[path]` names a file of the tool.
    ///
    /// Expected behavior:
    /// - the reads are, sorted by path, `crates/kernel/src/lib.rs` and
    ///   `crates/map.toml` by `xtask`, and `docs/spec/kernel.md` and the
    ///   tool's file by `kernel`, and no other: not the case inside the
    ///   tool's folder, the path out of the root or the literal with an
    ///   escape.
    #[test]
    fn a_file_outside_the_crate_s_folder_is_the_crate_s_and_one_inside_is_not() {
        assert_eq!(
            reads(&context(), SCANNED),
            [
                Read {
                    path: "crates/kernel/src/lib.rs".to_owned(),
                    package: "xtask".to_owned()
                },
                Read {
                    path: "crates/map.toml".to_owned(),
                    package: "xtask".to_owned()
                },
                Read {
                    path: "docs/spec/kernel.md".to_owned(),
                    package: "kernel".to_owned()
                },
                Read {
                    path: "tools/xtask/tests/verify/fake.rs".to_owned(),
                    package: "kernel".to_owned()
                },
            ]
        );
    }

    /// A path's literal is read plain or raw, and a path is joined to its
    /// folder.
    ///
    /// Scenario: five literals: a plain string, a raw string with a hash, a raw
    /// string without one, a string that holds an escape, and a word that is no
    /// string; and two paths joined to a folder, one that climbs four folders
    /// and one with `.` and `..` in it.
    ///
    /// Expected behavior:
    /// - the plain and the two raw strings are read as their text;
    /// - the string with an escape and the word are not read;
    /// - `../../../../crates/map.toml` from `tools/xtask/src/map` is
    ///   `crates/map.toml`;
    /// - `./c/../d` from `a/b` is `a/b/d`.
    #[test]
    fn a_literal_is_read_plain_or_raw_and_a_path_is_joined() {
        assert_eq!(literal("\"a/b\"").as_deref(), Some("a/b"));
        assert_eq!(literal("r#\"a/b\"#").as_deref(), Some("a/b"));
        assert_eq!(literal("r\"a\"").as_deref(), Some("a"));
        assert_eq!(literal("\"a\\nb\""), None);
        assert_eq!(literal("x"), None);
        assert_eq!(
            joined("tools/xtask/src/map", "../../../../crates/map.toml"),
            "crates/map.toml"
        );
        assert_eq!(joined("a/b", "./c/../d"), "a/b/d");
    }
}
