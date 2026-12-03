// SPDX-License-Identifier: Apache-2.0
//! What the workspace declares, as the map lint reads it: each member, the
//! dependencies its manifest declares and in which section, and its examples
//! and benches, from `cargo metadata --no-deps`; the entries of `members` in
//! the root `Cargo.toml`; and every crate on disk under `crates/` and `tools/`.

use std::path::Path;

use serde_json::Value;
use toml::de::{DeTable, DeValue};

use crate::finding::relative;
use crate::map::table::line_of;
use crate::system::System;

/// The folders under which every crate of the repository sits.
pub const CRATE_FOLDERS: [&str; 2] = ["crates", "tools"];

/// What a crate of the product's package name opens with, as it is published.
pub const PUBLISHED: &str = "munus-";

/// Returns a crate's word, the name its folder, the map and the code give it:
/// its package's name less [`PUBLISHED`], such as `wire` for `munus-wire`.
#[must_use]
pub fn word(package: &str) -> &str {
    package.strip_prefix(PUBLISHED).unwrap_or(package)
}

/// Returns the package name that a crate of the product in a folder named
/// `leaf` is published under: `munus-<leaf>`, save the program, the one crate
/// whose folder is the published prefix's own word, `munus`, which is
/// published as that word alone, so that `cargo install munus` builds it.
#[must_use]
pub fn published(leaf: &str) -> String {
    if PUBLISHED.strip_suffix('-') == Some(leaf) {
        leaf.to_owned()
    } else {
        format!("{PUBLISHED}{leaf}")
    }
}

/// Names the section of a manifest that declares a dependency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    /// `[dependencies]`: the crate's own code uses it.
    Normal,
    /// `[dev-dependencies]`: its tests, benches and examples use it.
    Tests,
    /// `[build-dependencies]`: its build script uses it.
    Build,
}

impl Section {
    /// Returns the section's table, as a manifest spells it.
    #[must_use]
    pub const fn table(self) -> &'static str {
        match self {
            Self::Normal => "dependencies",
            Self::Tests => "dev-dependencies",
            Self::Build => "build-dependencies",
        }
    }
}

/// Holds one dependency that a member's manifest declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dependency {
    /// The crate depended on, by its package name.
    pub name: String,
    /// The key that declares it, which differs from the name when renamed.
    pub key: String,
    /// The section that declares it.
    pub section: Section,
    /// Its folder from the root, for a dependency by path.
    pub folder: Option<String>,
    /// The target it is declared for, such as `cfg(unix)`, when its section
    /// sits under a `[target.<target>]` table.
    pub target: Option<String>,
}

/// Holds one member of the workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    /// The crate's package name.
    pub name: String,
    /// Its word, the name the map and the code give it ([`word`]).
    pub word: String,
    /// Its folder, from the root.
    pub folder: String,
    /// Its manifest, from the root.
    pub manifest: String,
    /// The dependencies its manifest declares.
    pub dependencies: Vec<Dependency>,
    /// Its examples and benches.
    pub examples_and_benches: Vec<Program>,
}

/// Holds one example or bench of a member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// The program as a reader names it, such as ``example `serve` ``.
    pub named: String,
    /// Its root file, from the root: where `cargo metadata` puts it, or else
    /// where Cargo looks for it, `examples/<name>.rs` or `benches/<name>.rs`.
    pub file: String,
}

/// Reads the members from what `cargo metadata --no-deps` printed.
///
/// # Errors
///
/// Returns what is missing when the text is not cargo's description of a
/// workspace.
pub fn members(text: &str, root: &Path) -> Result<Vec<Member>, String> {
    let metadata: Value =
        serde_json::from_str(text).map_err(|error| format!("no JSON: {error}"))?;
    let packages = metadata
        .get("packages")
        .and_then(Value::as_array)
        .ok_or("no `packages`")?;
    packages
        .iter()
        .map(|package| member(package, root))
        .collect()
}

fn member(package: &Value, root: &Path) -> Result<Member, String> {
    let name = text_at(package, "name")?;
    let manifest = relative(&text_at(package, "manifest_path")?, root);
    let folder = manifest
        .trim_end_matches("Cargo.toml")
        .trim_end_matches('/')
        .to_owned();
    let dependencies = list_at(package, "dependencies")?
        .iter()
        .map(|dependency| declared(dependency, root))
        .collect::<Result<_, _>>()?;
    let mut examples_and_benches = Vec::new();
    for target in list_at(package, "targets")? {
        let kinds = list_at(target, "kind")?;
        for (kind, folder_of_kind) in [("example", "examples"), ("bench", "benches")] {
            if kinds.iter().any(|found| found.as_str() == Some(kind)) {
                let name = text_at(target, "name")?;
                let file = target.get("src_path").and_then(Value::as_str).map_or_else(
                    || format!("{folder}/{folder_of_kind}/{name}.rs"),
                    |path| relative(path, root),
                );
                examples_and_benches.push(Program {
                    named: format!("{kind} `{name}`"),
                    file,
                });
            }
        }
    }
    Ok(Member {
        word: word(&name).to_owned(),
        name,
        folder,
        manifest,
        dependencies,
        examples_and_benches,
    })
}

fn declared(dependency: &Value, root: &Path) -> Result<Dependency, String> {
    let name = text_at(dependency, "name")?;
    let section = match dependency.get("kind").and_then(Value::as_str) {
        None | Some("normal") => Section::Normal,
        Some("dev") => Section::Tests,
        Some("build") => Section::Build,
        Some(other) => return Err(format!("a dependency of the unknown kind `{other}`")),
    };
    let key = dependency
        .get("rename")
        .and_then(Value::as_str)
        .map_or_else(|| name.clone(), str::to_owned);
    let folder = dependency
        .get("path")
        .and_then(Value::as_str)
        .map(|path| relative(path, root));
    let target = dependency
        .get("target")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Ok(Dependency {
        name,
        key,
        section,
        folder,
        target,
    })
}

fn list_at<'v>(value: &'v Value, key: &str) -> Result<&'v Vec<Value>, String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("no `{key}`"))
}

fn text_at(value: &Value, key: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("no `{key}`"))
}

/// Returns each entry of `members` in a root manifest, with its line.
///
/// # Errors
///
/// Returns the reason when the manifest is not TOML that can be read.
pub fn entries(manifest: &str) -> Result<Vec<(String, u32)>, String> {
    let document = DeTable::parse(manifest).map_err(|error| error.message().trim().to_owned())?;
    let Some(DeValue::Array(members)) = document
        .get_ref()
        .get("workspace")
        .and_then(|workspace| workspace.get_ref().as_table())
        .and_then(|workspace| workspace.get("members"))
        .map(toml::Spanned::get_ref)
    else {
        return Ok(Vec::new());
    };
    Ok(members
        .into_iter()
        .filter_map(|entry| {
            let text = entry.get_ref().as_str()?;
            Some((text.to_owned(), line_of(manifest, entry.span().start)))
        })
        .collect())
}

/// Returns the line of a manifest that declares `dependency`: its key in its
/// section, under the `[target.<target>]` table that cargo names for it when
/// it names one, and else at the top; 1 when the key is not found there.
/// Cargo prints a target in its own spelling, so where no table carries it
/// the table that differs from it in white space alone is the one meant.
#[must_use]
pub fn declared_at(manifest: &str, dependency: &Dependency) -> u32 {
    let Ok(document) = DeTable::parse(manifest) else {
        return 1;
    };
    let top = document.get_ref();
    let under = dependency.target.as_ref().and_then(|wanted| {
        let targets = top
            .get("target")
            .and_then(|targets| targets.get_ref().as_table())?;
        targets
            .get(wanted.as_str())
            .or_else(|| {
                targets
                    .iter()
                    .find(|(key, _)| squeezed(key.get_ref()) == squeezed(wanted))
                    .map(|(_, table)| table)
            })
            .and_then(|target| target.get_ref().as_table())
    });
    let table = match (&dependency.target, under) {
        (None, _) => Some(top),
        (Some(_), found) => found,
    };
    table
        .into_iter()
        .filter_map(|table| table.get(dependency.section.table()))
        .filter_map(|section| section.get_ref().as_table())
        .find_map(|section| {
            section
                .keys()
                .find(|key| key.get_ref() == dependency.key.as_str())
        })
        .map_or(1, |key| line_of(manifest, key.span().start))
}

/// A target's spelling with its white space taken out.
fn squeezed(target: &str) -> String {
    target
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .collect()
}

/// Returns the folder, from the root, of every crate on disk under
/// [`CRATE_FOLDERS`]. A crate's own folder is not searched further, nor a
/// folder named `target` or one whose name opens with a dot.
#[must_use]
pub fn on_disk(system: &dyn System, root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending: Vec<_> = CRATE_FOLDERS
        .iter()
        .map(|folder| root.join(folder))
        .collect();
    while let Some(folder) = pending.pop() {
        let entries = system.list(&folder);
        if entries
            .iter()
            .any(|entry| entry.file_name().is_some_and(|name| name == "Cargo.toml"))
        {
            found.push(relative(&folder.to_string_lossy(), root));
            continue;
        }
        pending.extend(entries.into_iter().filter(|entry| {
            entry
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name != "target" && !name.starts_with('.'))
        }));
    }
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::{Dependency, Section, declared_at, entries, members};
    use std::path::Path;

    fn dependency(key: &str, section: Section) -> Dependency {
        Dependency {
            name: key.to_owned(),
            key: key.to_owned(),
            section,
            folder: None,
            target: None,
        }
    }

    fn for_target(key: &str, section: Section, target: &str) -> Dependency {
        Dependency {
            target: Some(target.to_owned()),
            ..dependency(key, section)
        }
    }

    /// A declared dependency is found at its line in its own section, and else
    /// at line 1.
    ///
    /// Scenario: the manifest of `store`, which declares `kernel` among its
    /// tests' dependencies at line 5 and among its dependencies at line 8, and
    /// not among its build's.
    ///
    /// Expected behavior:
    /// - `kernel` as a dependency is at line 8;
    /// - `kernel` as a dependency of the tests is at line 5;
    /// - `kernel` as a dependency of the build is at line 1.
    #[test]
    fn a_dependency_is_found_in_its_own_section() {
        let manifest = "[package]\nname = \"store\"\n\n[dev-dependencies]\nkernel = { path = \"x\" }\n\n[dependencies]\nkernel.workspace = true\n";

        assert_eq!(
            declared_at(manifest, &dependency("kernel", Section::Normal)),
            8
        );
        assert_eq!(
            declared_at(manifest, &dependency("kernel", Section::Tests)),
            5
        );
        assert_eq!(
            declared_at(manifest, &dependency("kernel", Section::Build)),
            1
        );
    }

    /// A renamed dependency is found at the line of its key, not of its
    /// package.
    ///
    /// Scenario: the manifest of `egress`, which declares `wire` at line 5, and
    /// at line 6 the key `wire-types` for the package `wire`.
    ///
    /// Expected behavior:
    /// - the dependency on `wire` under the key `wire-types` is at line 6.
    #[test]
    fn a_renamed_dependency_is_found_at_its_key_not_its_package() {
        let manifest = "[package]\nname = \"egress\"\n\n[dependencies]\nwire = { path = \"z\" }\nwire-types = { path = \"y\", package = \"wire\" }\n";
        let renamed = Dependency {
            name: "wire".to_owned(),
            key: "wire-types".to_owned(),
            section: Section::Normal,
            folder: None,
            target: None,
        };

        assert_eq!(declared_at(manifest, &renamed), 6);
    }

    /// A dependency declared as a table of its own, or under a target, is
    /// found.
    ///
    /// Scenario: the manifest of `store`, which declares `kernel` as the table
    /// `[dependencies.kernel]` at line 4, and `wire` among the tests'
    /// dependencies of the target `cfg(unix)` at line 8.
    ///
    /// Expected behavior:
    /// - `kernel` is at line 4;
    /// - `wire`, for the tests under `cfg(unix)`, is at line 8.
    #[test]
    fn a_dependency_declared_as_a_table_or_under_a_target_is_found() {
        let manifest = "[package]\nname = \"store\"\n\n[dependencies.kernel]\npath = \"x\"\n\n[target.'cfg(unix)'.dev-dependencies]\nwire = { path = \"y\" }\n";

        assert_eq!(
            declared_at(manifest, &dependency("kernel", Section::Normal)),
            4
        );
        assert_eq!(
            declared_at(manifest, &for_target("wire", Section::Tests, "cfg(unix)")),
            8
        );
    }

    /// One dependency under two targets is found under each, a target spelt
    /// with other spaces too.
    ///
    /// Scenario: the manifest of `store`, which declares `memchr` under the
    /// target `cfg(unix)` at line 5, and under a target of `any` at line 8
    /// written with no space after its comma; and the same dependency asked for
    /// with no target.
    ///
    /// Expected behavior:
    /// - `memchr` under `cfg(unix)` is at line 5;
    /// - `memchr` under the target of `any`, asked for with a space after the
    ///   comma, is at line 8;
    /// - `memchr` with no target is at line 1.
    #[test]
    fn one_dependency_under_two_targets_is_found_under_each_and_a_respelled_target_too() {
        let manifest = "[package]\nname = \"store\"\n\n[target.'cfg(unix)'.dependencies]\nmemchr = \"2\"\n\n[target.'cfg(any(windows,target_os = \"wasi\"))'.dependencies]\nmemchr = \"2\"\n";

        assert_eq!(
            declared_at(
                manifest,
                &for_target("memchr", Section::Normal, "cfg(unix)")
            ),
            5
        );
        assert_eq!(
            declared_at(
                manifest,
                &for_target(
                    "memchr",
                    Section::Normal,
                    "cfg(any(windows, target_os = \"wasi\"))"
                )
            ),
            8
        );
        assert_eq!(
            declared_at(manifest, &dependency("memchr", Section::Normal)),
            1
        );
    }

    /// Each entry of `members` comes with its line.
    ///
    /// Scenario: a root manifest whose `members` lists `crates/wire` twice, at
    /// lines 3 and 4.
    ///
    /// Expected behavior:
    /// - the entries are `crates/wire` at line 3 and `crates/wire` at line 4.
    #[test]
    fn each_entry_of_members_comes_with_its_line() {
        let manifest = "[workspace]\nmembers = [\n  \"crates/wire\",\n  \"crates/wire\",\n]\n";

        assert_eq!(
            entries(manifest),
            Ok(vec![
                ("crates/wire".to_owned(), 3),
                ("crates/wire".to_owned(), 4)
            ])
        );
    }

    /// `cargo metadata` gives each dependency's section, rename and folder, and
    /// each example.
    ///
    /// Scenario: what `cargo metadata` prints for the crate `egress` at
    /// `crates/utils/egress`: `wire` as a dependency of its tests, `wire` again
    /// as a dependency of its build renamed `w2`, both by path, and `memchr`
    /// from a registry; and its targets, a library and the example `ex`.
    ///
    /// Expected behavior:
    /// - the crate's folder is `crates/utils/egress`;
    /// - its examples and benches are ``example `ex` `` alone, at
    ///   `examples/ex.rs` of its folder, where Cargo looks with no
    ///   `src_path`;
    /// - its dependencies are, in order, `wire` of its tests from
    ///   `crates/wire`, `w2` of its build from `crates/wire`, and `memchr` with
    ///   no folder.
    #[test]
    fn the_metadata_gives_each_section_rename_folder_and_example() {
        let text = r#"{"packages":[{"name":"egress","manifest_path":"/r/crates/utils/egress/Cargo.toml",
            "dependencies":[{"name":"wire","kind":"dev","rename":null,"path":"/r/crates/wire"},
                            {"name":"wire","kind":"build","rename":"w2","path":"/r/crates/wire"},
                            {"name":"memchr","kind":null,"rename":null}],
            "targets":[{"name":"egress","kind":["lib"]},{"name":"ex","kind":["example"]}]}]}"#;

        let read = members(text, Path::new("/r")).expect("the metadata is whole");

        assert_eq!(read[0].folder, "crates/utils/egress");
        let programs: Vec<(&str, &str)> = read[0]
            .examples_and_benches
            .iter()
            .map(|program| (program.named.as_str(), program.file.as_str()))
            .collect();
        assert_eq!(
            programs,
            [("example `ex`", "crates/utils/egress/examples/ex.rs")]
        );
        let sections: Vec<(Section, &str, Option<&str>)> = read[0]
            .dependencies
            .iter()
            .map(|found| (found.section, found.key.as_str(), found.folder.as_deref()))
            .collect();
        assert_eq!(
            sections,
            [
                (Section::Tests, "wire", Some("crates/wire")),
                (Section::Build, "w2", Some("crates/wire")),
                (Section::Normal, "memchr", None),
            ]
        );
    }

    /// `cargo metadata` that gives a crate no `dependencies` is refused.
    ///
    /// Scenario: what `cargo metadata` prints for one crate, with no
    /// `dependencies`.
    ///
    /// Expected behavior:
    /// - it is refused with ``no `dependencies` ``.
    #[test]
    fn metadata_without_dependencies_is_refused() {
        let text = r#"{"packages":[{"name":"a","manifest_path":"/r/a/Cargo.toml","targets":[]}]}"#;

        assert_eq!(
            members(text, Path::new("/r")),
            Err("no `dependencies`".to_owned())
        );
    }
}
