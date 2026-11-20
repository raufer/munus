// SPDX-License-Identifier: Apache-2.0
//! The two homes of what a release states, and the files that may not state
//! it again. The version is `version` of `[workspace.package]` in the root
//! `Cargo.toml`, which every published crate inherits; the scope on npm and
//! the project on `PyPI` are `npm-scope` and `pypi-project` of
//! `packaging/release.toml`. A published crate that states a version of its
//! own is a finding at that line, and so is a line of the workflow, or of a
//! file under `packaging/` other than the home, that spells the scope or the
//! version: that file is to read it from its home.

use std::path::{Path, PathBuf};

use toml::de::{DeTable, DeValue};

use crate::context::Context;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::map::table::line_of;
use crate::release::{HOME, LINT, WORKFLOW};
use crate::system::System;

/// What a release states, each read from its one home.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stated {
    /// The workspace's one version.
    pub version: String,
    /// The scope on npm, such as `@munus`.
    pub scope: String,
    /// The project on `PyPI`.
    pub project: String,
}

impl Stated {
    /// Reads the version from the root `Cargo.toml`, and the scope and the
    /// project from `packaging/release.toml`.
    ///
    /// # Errors
    ///
    /// Returns the outcome of a root `Cargo.toml` that cannot be read, which
    /// is this tool's failure, as the map lint's; or the finding at a home
    /// that lacks its key, or at `packaging/release.toml` when it cannot be
    /// read.
    pub fn read(context: &Context, system: &dyn System) -> Result<Self, Outcome> {
        let root = system
            .read(&context.root.join("Cargo.toml"))
            .map_err(|why| {
                Outcome::failed(ToolFailure::new(
                    "xtask",
                    &format!("The root `Cargo.toml` cannot be read: {why}"),
                    "Make the root `Cargo.toml` readable TOML, and run `cargo xtask verify` again.",
                ))
            })?;
        let home = system.read(&context.root.join(HOME)).unwrap_or_default();
        let found = |finding: Box<Finding>| Outcome::found(vec![*finding]);
        Ok(Self {
            version: key(&root, "Cargo.toml", &["workspace", "package", "version"])
                .map_err(found)?,
            scope: key(&home, HOME, &["npm-scope"]).map_err(found)?,
            project: key(&home, HOME, &["pypi-project"]).map_err(found)?,
        })
    }
}

/// The string at `path` of the TOML `text` of the file `file`.
fn key(text: &str, file: &str, path: &[&str]) -> Result<String, Box<Finding>> {
    let named = path.join(".");
    let missing = || {
        Box::new(Finding::new(
            LINT,
            file,
            1,
            &format!(
                "`{file}` states no `{named}` that can be read, and every artefact of a release takes it from there"
            ),
            &format!("Give `{named}` as a string in `{file}`."),
        ))
    };
    let document = DeTable::parse(text).map_err(|_| missing())?;
    let (last, tables) = path.split_last().ok_or_else(missing)?;
    let mut table = document.get_ref();
    for name in tables {
        table = table
            .get(*name)
            .and_then(|value| value.get_ref().as_table())
            .ok_or_else(missing)?;
    }
    match table.get(*last).map(toml::Spanned::get_ref) {
        Some(DeValue::String(value)) if !value.is_empty() => Ok(value.to_string()),
        Some(_) | None => Err(missing()),
    }
}

/// The finding of each published crate whose manifest states a version of
/// its own, at that line, instead of `version.workspace = true`.
#[must_use]
pub fn inherited(context: &Context, system: &dyn System) -> Vec<Finding> {
    context
        .packages
        .iter()
        .filter(|member| member.published.is_some())
        .filter_map(|member| {
            let text = system.read(&context.root.join(&member.manifest)).ok()?;
            let document = DeTable::parse(&text).ok()?;
            let package = document.get_ref().get("package")?.get_ref().as_table()?;
            let (key, value) = package.get_key_value("version")?;
            let inherits = value
                .get_ref()
                .as_table()
                .and_then(|table| table.get("workspace"))
                .is_some_and(|workspace| matches!(workspace.get_ref(), DeValue::Boolean(true)));
            (!inherits).then(|| {
                Finding::new(
                    LINT,
                    &member.manifest,
                    line_of(&text, key.span().start),
                    &format!("The published crate `{}` states a version of its own, and every artefact of a release takes the workspace's one version", member.name),
                    "Write `version.workspace = true`, so that the crate takes `version` of `[workspace.package]` in the root `Cargo.toml`.",
                )
            })
        })
        .collect()
}

/// The finding of each line of the workflow, or of a file under `packaging/`
/// other than the home, that spells the scope or the version.
#[must_use]
pub fn elsewhere(context: &Context, system: &dyn System, stated: &Stated) -> Vec<Finding> {
    let mut files = vec![context.root.join(WORKFLOW)];
    files.extend(under(system, &context.root.join("packaging")));
    files
        .iter()
        .filter(|path| !path.ends_with(HOME))
        .filter_map(|path| Some((path, system.read(path).ok()?)))
        .flat_map(|(path, text)| {
            let shown = crate::finding::relative(&path.display().to_string(), &context.root);
            spelled(&text, stated)
                .into_iter()
                .map(move |(line, what)| {
                    let (word, home) = (what.word(), what.home());
                    Finding::new(
                        LINT,
                        &shown,
                        line,
                        &format!("The line spells the {word} `{}`, which `{home}` states once", what.value(stated)),
                        &format!("Read the {word} from `{home}` instead, so that a change to it is one line."),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Names what a line may spell that has its home elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spelled {
    /// The scope on npm.
    Scope,
    /// The workspace's version.
    Version,
}

impl Spelled {
    /// The word a finding uses for it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Scope => "scope",
            Self::Version => "version",
        }
    }

    /// The file that states it once.
    #[must_use]
    pub const fn home(self) -> &'static str {
        match self {
            Self::Scope => HOME,
            Self::Version => "Cargo.toml",
        }
    }

    /// Its value, as stated.
    #[must_use]
    pub fn value(self, stated: &Stated) -> &str {
        match self {
            Self::Scope => &stated.scope,
            Self::Version => &stated.version,
        }
    }
}

/// Every file under `folder`, at any depth.
fn under(system: &dyn System, folder: &Path) -> Vec<PathBuf> {
    system
        .list(folder)
        .into_iter()
        .flat_map(|entry| {
            let inner = under(system, &entry);
            if inner.is_empty() { vec![entry] } else { inner }
        })
        .collect()
}

/// Each line of `text` that spells the scope, or the version as a value of
/// its own: after a quote, `@`, `-`, `=` or a space, and before no digit and
/// no dot with a digit after it, so that `0.1.0` is not found in `10.1.0` or
/// `0.1.0.1`, and is found in `-0.1.0.tgz`.
#[must_use]
pub fn spelled(text: &str, stated: &Stated) -> Vec<(u32, Spelled)> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        if line.contains(&format!("{}/", stated.scope))
            || line.contains(&format!("\"{}\"", stated.scope))
        {
            found.push((number, Spelled::Scope));
        }
        if has_version(line, &stated.version) {
            found.push((number, Spelled::Version));
        }
    }
    found
}

/// Whether `line` holds `version` as a value of its own.
fn has_version(line: &str, version: &str) -> bool {
    line.match_indices(version).any(|(at, _)| {
        let before = line.get(..at).and_then(|head| head.chars().next_back());
        let mut after = line.get(at + version.len()..).unwrap_or_default().chars();
        let longer = match after.next() {
            Some('.') => after.next().is_some_and(|c| c.is_ascii_digit()),
            Some(c) => c.is_ascii_digit(),
            None => false,
        };
        before.is_some_and(|c| matches!(c, '"' | '\'' | '@' | '-' | '=' | ' ')) && !longer
    })
}

#[cfg(test)]
mod tests {
    use super::{Spelled, Stated, has_version, key, spelled};

    fn stated() -> Stated {
        Stated {
            version: "0.1.0".to_owned(),
            scope: "@munus".to_owned(),
            project: "munus".to_owned(),
        }
    }

    #[test]
    fn the_version_is_found_as_a_value_and_not_inside_another() {
        assert!(has_version("version = \"0.1.0\"", "0.1.0"));
        assert!(has_version("npm pack munus-linux-x64-0.1.0.tgz", "0.1.0"));
        assert!(has_version("uv==0.1.0", "0.1.0"));
        assert!(!has_version("uses: x@abc # v10.1.0", "0.1.0"));
        assert!(!has_version("cargo-cyclonedx 0.1.0.1", "0.1.0"));
        assert!(!has_version("v0.1.0", "0.1.0"));
    }

    #[test]
    fn the_scope_is_found_as_a_name_s_scope_or_a_value() {
        let found = spelled(
            "a\nname: \"@munus/munus\"\nscope=\"@munus\"\n@munusx\n",
            &stated(),
        );

        assert_eq!(found, [(2, Spelled::Scope), (3, Spelled::Scope)]);
    }

    #[test]
    fn a_home_without_its_key_names_the_key() {
        let missing = key(
            "[workspace]\n",
            "Cargo.toml",
            &["workspace", "package", "version"],
        )
        .expect_err("no version");

        assert!(
            missing
                .message
                .starts_with("`Cargo.toml` states no `workspace.package.version`")
        );
        assert_eq!(
            key(
                "npm-scope = \"@munus\"\n",
                "packaging/release.toml",
                &["npm-scope"]
            )
            .ok(),
            Some("@munus".to_owned())
        );
    }
}
