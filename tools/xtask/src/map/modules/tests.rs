// SPDX-License-Identifier: Apache-2.0
//! The reader and the graph together: each way Rust lets a module name
//! another of its own crate is a use on the knot it closes, at its own line.

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::map::modules::graph::{edges, on_knots};
use crate::map::modules::tree::read;
use crate::system::{Invocation, Output, RunError, System};

/// A machine that holds these files, each path under `/r`, and nothing else.
pub struct Files(pub Vec<(String, String)>);

impl System for Files {
    fn run(&self, _: &Invocation) -> Result<Output, RunError> {
        Err(RunError::NotFound)
    }
    fn read(&self, path: &Path) -> Result<String, String> {
        self.0
            .iter()
            .find(|(file, _)| Path::new("/r").join(file) == path)
            .map(|(_, text)| text.clone())
            .ok_or_else(|| "none".to_owned())
    }
    fn remove(&self, _: &Path) -> Result<(), String> {
        Ok(())
    }
    fn write(&self, _: &Path, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn list(&self, _: &Path) -> Vec<PathBuf> {
        Vec::new()
    }
    fn var(&self, _: &str) -> Option<String> {
        None
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "the trait asks for a clock, and no read here asks it"
    )]
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// The lines of `driver.rs` that lie on a knot, in a crate whose root
/// declares `driver` and `form`, names `form`'s `Query` again and brings
/// all of `form`'s items by a glob, where `form` uses `driver` at its top
/// and `driver` holds `text`.
fn knotted(text: &str) -> Vec<u32> {
    let files = Files(
        [
            (
                "c/src/lib.rs",
                "mod driver;\nmod form;\npub use form::Query;\npub use form::*;\n",
            ),
            (
                "c/src/form.rs",
                "use crate::driver::Built;\n\npub struct Query;\n\npub struct Glob;\n",
            ),
            ("c/src/driver.rs", text),
        ]
        .into_iter()
        .map(|(file, text)| (file.to_owned(), text.to_owned()))
        .collect(),
    );
    let read = read("c/src/lib.rs", Path::new("/r"), &files);
    on_knots(&edges(&read))
        .into_iter()
        .filter(|on| on.file == "c/src/driver.rs")
        .map(|on| on.line)
        .collect()
}

/// Each way a module names another of its crate is a use on the circle it closes, at its own line.
///
/// Scenario: a crate whose module `form` uses `driver`, and whose root names
/// `form`'s `Query` again and brings `form`'s items by a glob; `driver`
/// names `form` once, in one of the ways Rust allows, the way varying from
/// case to case: a `use` at its top, a path in the code with no `use`,
/// `super` renamed, a glob, a nested group with `self`, a renamed leaf of a
/// group, a `use` in a function's body or in an inline module,
/// `self::super`, a module that the root's glob brings, a leaf on its own
/// line of a group, the root's name for `form`'s item, and the root's glob
/// for `form`'s other item.
///
/// Expected behavior:
/// - in each case, the one line of `driver` on the knot is the line that
///   names `form`.
#[test]
fn each_way_a_module_names_another_is_a_use_on_the_circle_it_closes_at_its_own_line() {
    let cases: [(&str, u32); 13] = [
        ("use crate::form::Query;\n", 1),
        ("type Planted = crate::form::Query;\n", 1),
        ("use super::form as planted;\n", 1),
        ("use crate::form::*;\n", 1),
        ("use crate::{form::{self as planted}};\n", 1),
        ("use crate::{form::Query as Planted};\n", 1),
        (
            "pub struct Built;\n\nfn planted() {\n    use crate::form::Query;\n}\n",
            4,
        ),
        ("mod inner {\n    use crate::form::Query;\n}\n", 2),
        ("fn planted() {\n    self::super::form::Query;\n}\n", 2),
        ("use super::*;\n\nfn planted() {\n    form::Query;\n}\n", 4),
        ("use crate::{\n    Other,\n    form::Query,\n};\n", 3),
        ("use crate::Query;\n", 1),
        ("use crate::Glob;\n", 1),
    ];
    for (text, line) in cases {
        assert_eq!(knotted(text), [line], "{text}");
    }
}

/// A name a `use` or a glob already brought, and a test's module, add no line of their own.
///
/// Scenario: the same crate; `driver` names `form` by `use crate::form;`
/// and then calls through `form::`, once with the root's items brought by
/// `use super::*;` beside it; or it brings `form`'s items by a glob and then
/// names `Query::` in its code; in a last case, only a module under
/// `#[cfg(test)]` names `form`.
///
/// Expected behavior:
/// - the `use` and the glob are each the one line on the knot, and the
///   code's paths through them none, the root's glob beside them or not;
/// - the test's module gives no line.
#[test]
fn a_name_a_use_or_a_glob_brought_and_a_test_s_module_add_no_line_of_their_own() {
    assert_eq!(
        knotted("use crate::form;\n\nfn planted() {\n    form::Query;\n}\n"),
        [1]
    );
    assert_eq!(
        knotted("use super::*;\nuse crate::form;\n\nfn planted() {\n    form::Query;\n}\n"),
        [2]
    );
    assert_eq!(
        knotted("use crate::form::*;\n\nfn planted() {\n    Query::new();\n}\n"),
        [1]
    );
    assert_eq!(
        knotted("#[cfg(test)]\nmod tests {\n    use crate::form::Query;\n}\n"),
        Vec::<u32>::new()
    );
}
