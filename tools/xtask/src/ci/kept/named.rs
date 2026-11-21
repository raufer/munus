// SPDX-License-Identifier: Apache-2.0
//! The name that a `Test-Change` trailer gives a lost test: the id that
//! `TEST-016` reads at the source, `<file>::<name in file>`, so that one
//! trailer answers both rules.
//!
//! **A Rust test's file** is found from the base's tree. Its binary's root
//! is the target's file by its kind and name (`src/lib.rs`; `src/bin/<n>.rs`,
//! `src/bin/<n>/main.rs` or `src/main.rs`; `tests/<n>.rs` or
//! `tests/<n>/main.rs`); then, along the test's full name, the deepest
//! module that is a file of the base, `<path>.rs` or `<path>/mod.rs` under
//! the root's folder, a raw identifier's `r#` dropped. What follows that
//! module is the name in the file. A test whose root is no file of the base
//! is named at its crate's `Cargo.toml`, by its full name.
//!
//! **A model's test** is its model's folder, the file of its node id, and the
//! rest of the node id. A trailer that names a parametrised test's function
//! answers for each of its cases.

use std::collections::BTreeSet;

use crate::known::branch::{self, Named, Spelling, TEST_CHANGE, Trailer};

use super::lists::Target;

/// Returns the file of the base that holds the test `name` of `target`, and
/// its name in that file, given the files of the base under its crate.
#[must_use]
pub fn rust(target: &Target, name: &str, files: &BTreeSet<String>) -> (String, String) {
    let at = |inner: &str| {
        if target.folder.is_empty() {
            inner.to_owned()
        } else {
            format!("{}/{inner}", target.folder)
        }
    };
    let n = &target.name;
    let roots: Vec<(String, String)> = match target.kind.as_str() {
        "bin" => vec![
            (format!("src/bin/{n}.rs"), format!("src/bin/{n}")),
            (format!("src/bin/{n}/main.rs"), format!("src/bin/{n}")),
            ("src/main.rs".to_owned(), "src".to_owned()),
        ],
        "test" | "bench" | "example" => {
            let folder = match target.kind.as_str() {
                "test" => "tests",
                "bench" => "benches",
                _ => "examples",
            };
            vec![
                (format!("{folder}/{n}.rs"), format!("{folder}/{n}")),
                (format!("{folder}/{n}/main.rs"), format!("{folder}/{n}")),
            ]
        }
        _ => vec![("src/lib.rs".to_owned(), "src".to_owned())],
    };
    let Some((root, base)) = roots
        .into_iter()
        .map(|(root, base)| (at(&root), at(&base)))
        .find(|(root, _)| files.contains(root))
    else {
        return (at("Cargo.toml"), name.to_owned());
    };
    let parts: Vec<&str> = name.split("::").collect();
    for depth in (1..parts.len()).rev() {
        let modules: Vec<&str> = parts
            .iter()
            .take(depth)
            .map(|part| part.strip_prefix("r#").unwrap_or(part))
            .collect();
        let path = modules.join("/");
        for file in [format!("{base}/{path}.rs"), format!("{base}/{path}/mod.rs")] {
            if files.contains(&file) {
                let rest = parts
                    .get(depth..)
                    .map_or_else(String::new, |rest| rest.join("::"));
                return (file, rest);
            }
        }
    }
    (root, name.to_owned())
}

/// Returns the file of a model's test and its name in that file.
#[must_use]
pub fn python(model: &str, node: &str) -> (String, String) {
    let (file, name) = node.split_once("::").unwrap_or((node, ""));
    (format!("{model}/{file}"), name.to_owned())
}

/// Returns how the trailers name the test `id`, the id of its function
/// beside it when it is a parametrised case: with a reason when either is
/// named with one.
#[must_use]
pub fn named(trailers: &[Trailer], id: &str) -> Named {
    let own = branch::named(trailers, TEST_CHANGE, id, Spelling::Flat);
    let function = id
        .rsplit_once("::")
        .and_then(|(_, name)| name.contains('[').then(|| id.split_once('[')))
        .flatten()
        .map_or(Named::No, |(function, _)| {
            branch::named(trailers, TEST_CHANGE, function, Spelling::Flat)
        });
    [Named::WithReason, Named::WithoutReason]
        .into_iter()
        .find(|wanted| own == *wanted || function == *wanted)
        .unwrap_or(Named::No)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{Named, Target, named, python, rust};
    use crate::known::branch::Trailer;

    fn target(kind: &str, name: &str) -> Target {
        Target {
            folder: "tools/x".to_owned(),
            kind: kind.to_owned(),
            name: name.to_owned(),
        }
    }

    /// A Rust test is named by the deepest file of its module path, under its
    /// binary's root.
    ///
    /// Scenario: the base's files of a crate at `tools/x`: `src/lib.rs`,
    /// `src/finding.rs`, `src/gen.rs`, `src/known/mod.rs`, `tests/verify/main.rs`
    /// and `tests/verify/map/version.rs`. What varies is the test: a unit
    /// test in an inline `tests` module of `finding`, one of `r#gen`, one of
    /// `known::weakened` whose file is not in the base, a test of the binary
    /// `verify` in `map::version`, one at that binary's root, and a test of
    /// a binary `other` whose root is no file of the base.
    ///
    /// Expected behavior:
    /// - each is named at the file and by the name in the file that its row
    ///   says.
    #[test]
    fn a_rust_test_is_named_by_the_deepest_file_of_its_module_path() {
        let files: BTreeSet<String> = [
            "tools/x/src/lib.rs",
            "tools/x/src/finding.rs",
            "tools/x/src/gen.rs",
            "tools/x/src/known/mod.rs",
            "tools/x/tests/verify/main.rs",
            "tools/x/tests/verify/map/version.rs",
        ]
        .map(str::to_owned)
        .into();
        let cases = [
            (
                "lib",
                "x",
                "finding::tests::exits_one",
                "tools/x/src/finding.rs",
                "tests::exits_one",
            ),
            (
                "lib",
                "x",
                "r#gen::tests::writes",
                "tools/x/src/gen.rs",
                "tests::writes",
            ),
            (
                "lib",
                "x",
                "known::weakened::tests::gone",
                "tools/x/src/known/mod.rs",
                "weakened::tests::gone",
            ),
            (
                "test",
                "verify",
                "map::version::named",
                "tools/x/tests/verify/map/version.rs",
                "named",
            ),
            (
                "test",
                "verify",
                "at_root",
                "tools/x/tests/verify/main.rs",
                "at_root",
            ),
            ("test", "other", "m::lost", "tools/x/Cargo.toml", "m::lost"),
        ];
        for (kind, binary, name, file, in_file) in cases {
            assert_eq!(
                rust(&target(kind, binary), name, &files),
                (file.to_owned(), in_file.to_owned()),
                "{name}"
            );
        }
    }

    /// A model's test is named by its model's folder, its file and the rest
    /// of its node id.
    ///
    /// Scenario: the node id `tests/test_a.py::TestB::test_c[one]` of the
    /// model `models/m`.
    ///
    /// Expected behavior:
    /// - it is named at `models/m/tests/test_a.py`, as `TestB::test_c[one]`.
    #[test]
    fn a_model_s_test_is_named_by_its_folder_its_file_and_its_node_id() {
        assert_eq!(
            python("models/m", "tests/test_a.py::TestB::test_c[one]"),
            (
                "models/m/tests/test_a.py".to_owned(),
                "TestB::test_c[one]".to_owned()
            )
        );
    }

    /// A trailer names a case by its own id or by its function's, and a
    /// test that is no case by its own alone.
    ///
    /// Scenario: trailers each with a reason, and a table of ids: a case
    /// `a.py::t[one]` whose function `a.py::t` a trailer names; the same case
    /// when a trailer names `a.py::t[one]` itself; the case `a.py::t[two]`
    /// when only `a.py::t[one]` is named; a Rust test `a.rs::tests::t` when
    /// a trailer names `a.rs::tests::t[one]`; and the function's trailer with
    /// no reason. What varies is the trailer and the id.
    ///
    /// Expected behavior:
    /// - each id is named as its row says: with a reason, without one, or
    ///   not at all.
    #[test]
    fn a_trailer_names_a_case_by_its_own_id_or_its_function_s() {
        let trailer = |value: &str| Trailer {
            key: "Test-Change".to_owned(),
            value: value.to_owned(),
        };
        let cases = [
            ("a.py::t the cases moved", "a.py::t[one]", Named::WithReason),
            (
                "a.py::t[one] the case moved",
                "a.py::t[one]",
                Named::WithReason,
            ),
            ("a.py::t[one] the case moved", "a.py::t[two]", Named::No),
            (
                "a.rs::tests::t[one] no such case",
                "a.rs::tests::t",
                Named::No,
            ),
            ("a.py::t", "a.py::t[one]", Named::WithoutReason),
        ];
        for (value, id, expected) in cases {
            assert_eq!(named(&[trailer(value)], id), expected, "{value} / {id}");
        }
    }
}
