// SPDX-License-Identifier: Apache-2.0
//! Reads one crate's modules from its root file down, as the compiler finds
//! them: `mod <name>;` in `<name>.rs` or `<name>/mod.rs` beside the file, or
//! where `#[path]` says, and `mod <name> { … }` inline; and every use of one
//! module by another, at any depth of the module's items: each path of a
//! `use`, plain, grouped, renamed or a glob, and each path in the code. It
//! records the names that each module's `use`s and items give, and the
//! modules each glob brings, so that a path is followed through them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::map::modules::syntax::{
    Attribute, ITEMS, attribute, found_public, path_from, starts_path, use_tree,
};
use crate::map::modules::tokens::{Located, Token, tokens};
use crate::system::System;

/// A module's path from the crate's root, each part a name; empty for the
/// root.
pub type Module = Vec<String>;

/// Names where a use is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    /// In a `use`.
    Use,
    /// In the code, with no `use`.
    Code,
}

/// Holds one use: the module it is written in, the path as written, how,
/// and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Use {
    /// The module the use is written in.
    pub from: Module,
    /// The path, as written.
    pub path: Vec<String>,
    /// Whether it is written in a `use` or in the code.
    pub written: Written,
    /// The file, from the repository's root.
    pub file: String,
    /// The line of the path's last part.
    pub line: u32,
}

/// Holds a crate's modules, the names that its `use`s, items and globs
/// give, and its uses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Crate {
    /// Every module, and the file that holds it.
    pub modules: BTreeMap<Module, String>,
    /// Each name that a module's `use` gives, and the path it names, as
    /// written in that module.
    pub aliases: BTreeMap<(Module, String), Vec<String>>,
    /// Each name that a module's `pub use` gives, which a glob of that
    /// module brings to another.
    pub exported: BTreeSet<(Module, String)>,
    /// Each module's globs, each path as written in that module, and whether
    /// it is a `pub use`, which a glob of that module brings on.
    pub globs: BTreeMap<Module, Vec<(Vec<String>, bool)>>,
    /// Each name that a module declares as an item.
    pub items: BTreeSet<(Module, String)>,
    /// Every use.
    pub uses: Vec<Use>,
    /// Each module under `#[cfg(test)]`, whose uses are a test's and none of
    /// the crate's own.
    pub tests: BTreeSet<Module>,
}

/// Reads the crate whose root file is `root_file`, from the repository's
/// root `root`. A module whose file cannot be read is left out: the compiler
/// names it.
#[must_use]
pub fn read(root_file: &str, root: &Path, system: &dyn System) -> Crate {
    let mut read = Crate::default();
    let mut pending = vec![(Module::new(), root_file.to_owned(), Folder::Own)];
    while let Some((module, file, folder)) = pending.pop() {
        let Ok(text) = system.read(&root.join(&file)) else {
            continue;
        };
        read.modules.insert(module.clone(), file.clone());
        let folder = folder_of(&file, folder);
        let found = Reading {
            module,
            file,
            folder,
        }
        .read(&tokens(&text), &mut read);
        pending.extend(found.into_iter().filter_map(|(module, candidates, owns)| {
            candidates
                .into_iter()
                .find(|candidate| system.read(&root.join(candidate)).is_ok())
                .map(|file| (module, file, owns))
        }));
    }
    read
}

/// Names where a file's `mod <name>;` finds `<name>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Folder {
    /// In the file's own folder: a crate's root, or a file that `#[path]`
    /// gives.
    Own,
    /// In a folder named for the file, unless the file is a `mod.rs`.
    Named,
}

/// The folder where a file's `mod <name>;` finds `<name>`.
fn folder_of(file: &str, folder: Folder) -> String {
    let (parent, name) = file.rsplit_once('/').unwrap_or(("", file));
    match folder {
        Folder::Named if name != "mod.rs" => {
            format!("{parent}/{}", name.trim_end_matches(".rs"))
        }
        Folder::Own | Folder::Named => parent.to_owned(),
    }
}

/// One file being read.
struct Reading {
    module: Module,
    file: String,
    folder: String,
}

/// A module that a file declares, the files that may hold it, and where its
/// own `mod` declarations find their files.
type Declared = (Module, Vec<String>, Folder);

/// Where the reading of one file stands: the inline modules it is inside,
/// each with the depth of braces it opened at, and a `#[path]` waiting for
/// its `mod`.
#[derive(Default)]
struct Place {
    inline: Vec<(String, usize)>,
    depth: usize,
    path_attribute: Option<String>,
    tested: bool,
}

impl Reading {
    /// Reads the tokens of the file into `into`, and returns the modules it
    /// declares in files of their own.
    fn read(&self, found: &[Located], into: &mut Crate) -> Vec<Declared> {
        let mut declared = Vec::new();
        let mut place = Place::default();
        let mut at = 0;
        while let Some(here) = found.get(at) {
            let module: Module = self
                .module
                .iter()
                .cloned()
                .chain(place.inline.iter().map(|(name, _)| name.clone()))
                .collect();
            at = match &here.token {
                Token::Mark('#') => {
                    let (end, said) = attribute(found, at);
                    match said {
                        Attribute::Path(path) => place.path_attribute = Some(path),
                        Attribute::Test => place.tested = true,
                        Attribute::Other => {}
                    }
                    end
                }
                Token::Word(keyword) if keyword == "mod" => {
                    self.module_item(found, at, &module, &mut place, into, &mut declared)
                }
                Token::Word(keyword) if keyword == "use" => {
                    let public = found_public(found, at);
                    let (leaves, end) = use_tree(found, at + 1, Vec::new());
                    for leaf in leaves {
                        if leaf.glob {
                            into.globs
                                .entry(module.clone())
                                .or_default()
                                .push((leaf.path.clone(), public));
                        } else if let Some(name) = leaf.rename.or_else(|| leaf.path.last().cloned())
                            && name != "_"
                        {
                            if public {
                                into.exported.insert((module.clone(), name.clone()));
                            }
                            into.aliases
                                .insert((module.clone(), name), leaf.path.clone());
                        }
                        self.used(into, &module, leaf.path, Written::Use, leaf.line);
                    }
                    end
                }
                Token::Word(keyword) if ITEMS.contains(&keyword.as_str()) => {
                    if let Some(Token::Word(name)) = found.get(at + 1).map(|found| &found.token) {
                        into.items.insert((module.clone(), name.clone()));
                    }
                    at + 1
                }
                Token::Word(_) if starts_path(found, at) => {
                    let (path, end, line) = path_from(found, at);
                    self.used(into, &module, path, Written::Code, line);
                    end
                }
                Token::Mark(mark) => {
                    place.mark(*mark);
                    at + 1
                }
                Token::Word(_) | Token::Path | Token::Text(_) => at + 1,
            };
        }
        declared
    }

    fn used(
        &self,
        into: &mut Crate,
        module: &Module,
        path: Vec<String>,
        written: Written,
        line: u32,
    ) {
        into.uses.push(Use {
            from: module.clone(),
            path,
            written,
            file: self.file.clone(),
            line,
        });
    }

    /// Reads `mod <name>` at `at`: an inline module opens, and one in a file
    /// of its own is declared with the files that may hold it.
    fn module_item(
        &self,
        found: &[Located],
        at: usize,
        module: &Module,
        place: &mut Place,
        into: &mut Crate,
        declared: &mut Vec<Declared>,
    ) -> usize {
        let Some(Token::Word(name)) = found.get(at + 1).map(|found| &found.token) else {
            return at + 1;
        };
        let child: Module = module.iter().cloned().chain([name.clone()]).collect();
        if std::mem::take(&mut place.tested) {
            into.tests.insert(child.clone());
        }
        match found.get(at + 2).map(|found| &found.token) {
            Some(Token::Mark(';')) if into.tests.contains(&child) => {
                place.path_attribute = None;
                at + 3
            }
            Some(Token::Mark('{')) => {
                place.depth += 1;
                place.inline.push((name.clone(), place.depth));
                into.modules.insert(child, self.file.clone());
                place.path_attribute = None;
                at + 3
            }
            Some(Token::Mark(';')) => {
                let folder = std::iter::once(self.folder.clone())
                    .chain(place.inline.iter().map(|(name, _)| name.clone()))
                    .collect::<Vec<_>>()
                    .join("/");
                let declared_here = match place.path_attribute.take() {
                    Some(path) => {
                        let parent = self.file.rsplit_once('/').map_or("", |(parent, _)| parent);
                        (child, vec![join(parent, &path)], Folder::Own)
                    }
                    None => (
                        child,
                        vec![
                            join(&folder, &format!("{name}.rs")),
                            join(&folder, &format!("{name}/mod.rs")),
                        ],
                        Folder::Named,
                    ),
                };
                declared.push(declared_here);
                at + 3
            }
            Some(_) | None => at + 2,
        }
    }
}

impl Place {
    /// Follows a brace, which opens or closes a block and perhaps an inline
    /// module, and an item's end, which drops a `#[path]` that no `mod` took.
    fn mark(&mut self, mark: char) {
        match mark {
            '{' => self.depth += 1,
            '}' => {
                if self
                    .inline
                    .last()
                    .is_some_and(|(_, opened)| *opened == self.depth)
                {
                    self.inline.pop();
                }
                self.depth = self.depth.saturating_sub(1);
                self.path_attribute = None;
                self.tested = false;
            }
            ';' => {
                self.path_attribute = None;
                self.tested = false;
            }
            _ => {}
        }
    }
}

fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

#[cfg(test)]
mod tests {
    use super::{Crate, read};
    use crate::map::modules::tests::Files;
    use std::path::Path;

    /// The crate whose root file is `c/src/lib.rs` among `files`.
    fn crate_of(files: Vec<(&'static str, &'static str)>) -> Crate {
        read(
            "c/src/lib.rs",
            Path::new("/r"),
            &Files(
                files
                    .into_iter()
                    .map(|(file, text)| (file.to_owned(), text.to_owned()))
                    .collect(),
            ),
        )
    }

    /// Modules are found in files, in folders, by `#[path]` and inline, and a test's apart.
    ///
    /// Scenario: the crate's root declares `a` in a file with a child of its
    /// own, `b` as a folder's `mod.rs`, `c` by `#[path]`, `d` inline with an
    /// inline child, and under `#[cfg(test)]` a module `tests` in a file and a
    /// module `inline` inline.
    ///
    /// Expected behavior:
    /// - the modules are the root, `a`, `a::x`, `b`, `c`, `d`, `d::e` and
    ///   `inline`, and the file of `tests` is not read;
    /// - `tests` and `inline` are a test's modules.
    #[test]
    fn modules_are_found_in_files_folders_by_path_and_inline() {
        let read = crate_of(vec![
            (
                "c/src/lib.rs",
                "mod a;\nmod b;\n#[path = \"other.rs\"]\nmod c;\nmod d { mod e {} }\n#[cfg(test)]\nmod tests;\n#[cfg(test)]\nmod inline {}\n",
            ),
            ("c/src/tests.rs", "mod never;\n"),
            ("c/src/a.rs", "mod x;\n"),
            ("c/src/a/x.rs", ""),
            ("c/src/b/mod.rs", ""),
            ("c/src/other.rs", ""),
        ]);

        let names: Vec<String> = read
            .modules
            .keys()
            .map(|module| module.join("::"))
            .collect();
        assert_eq!(names, ["", "a", "a::x", "b", "c", "d", "d::e", "inline"]);
        let tests: Vec<String> = read.tests.iter().map(|module| module.join("::")).collect();
        assert_eq!(tests, ["inline", "tests"]);
    }

    /// Each path of a `use`, and each path from `crate`, `super` or `self`, is a use at its line.
    ///
    /// Scenario: the crate's root names `a::b` again as `c` by `pub use`, uses
    /// a tree of paths with a `self` and a glob, and in a function calls
    /// through `super`, calls a method on `self` and calls through `crate`.
    ///
    /// Expected behavior:
    /// - the uses are `a::b`, `crate::x`, `crate::x::y`, `crate::z`,
    ///   `super::g` and `crate::k::l`, each at its line, and the method
    ///   called on `self` is none;
    /// - the root gives the name `c` to the path `a::b`.
    #[test]
    fn each_path_of_a_use_and_each_path_from_crate_super_or_self_is_a_use_at_its_line() {
        let read = crate_of(vec![(
            "c/src/lib.rs",
            "pub use a::b as c;\nuse crate::{x::{self, y}, z::*};\nfn f() { super::g(); self.h(); crate::k::l(); }\n",
        )]);

        let uses: Vec<(String, u32)> = read
            .uses
            .iter()
            .map(|found| (found.path.join("::"), found.line))
            .collect();
        assert_eq!(
            uses,
            [
                ("a::b".to_owned(), 1),
                ("crate::x".to_owned(), 2),
                ("crate::x::y".to_owned(), 2),
                ("crate::z".to_owned(), 2),
                ("super::g".to_owned(), 3),
                ("crate::k::l".to_owned(), 3),
            ]
        );
        assert_eq!(
            read.aliases.get(&(Vec::new(), "c".to_owned())),
            Some(&vec!["a".to_owned(), "b".to_owned()])
        );
    }
}
