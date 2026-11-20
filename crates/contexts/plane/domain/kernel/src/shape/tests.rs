// SPDX-License-Identifier: Apache-2.0
//! Each word of the specification's table of words (§12) has exactly one type in the kernel,
//! and the kernel gives a type no word that the table lacks. The table is read from
//! `docs/spec/kernel.md` as the crate is built, with the repository's one reader of it, which
//! `cli` writes its words with; built outside the repository, the tests do not build.

use super::WORDS;

// Only the reader is used here; where the specification lies is said by `TEXT`.
#[expect(
    dead_code,
    reason = "`path` and `module` are the reader's, for `cli`'s folder and module"
)]
#[path = "../../../../../../cli/cli/tests/cli/spec.rs"]
mod spec;

/// The specification, as the repository holds it.
const TEXT: &str = include_str!("../../../../../../../docs/spec/kernel.md");

/// Each fault of the kernel's words, `words` as word and type, against the table's `rows`: a
/// word with no type, a word with more than one, and a type whose word the table lacks.
fn faults(rows: &[(String, String)], words: &[(&str, &str)]) -> Vec<String> {
    let mut faults = Vec::new();
    for (word, _) in rows {
        let types: Vec<&str> = words
            .iter()
            .filter(|(named, _)| named == word)
            .map(|(_, ty)| *ty)
            .collect();
        match types.as_slice() {
            [] => faults.push(format!(
                "`{word}` has no type in the kernel: give it one in `WORDS` of `src/shape/mod.rs`."
            )),
            [_] => {}
            [..] => faults.push(format!(
                "`{word}` has {} types in the kernel, `{}`, and a word has one: keep the one that is its meaning.",
                types.len(),
                types.join("`, `")
            )),
        }
    }
    for (word, ty) in words {
        if !rows.iter().any(|(listed, _)| listed == word) {
            faults.push(format!(
                "`{word}`, the word of `{ty}`, is not in the table of words: a word enters the specification first."
            ));
        }
    }
    faults
}

/// Each word of the table of words has exactly one type, and each type's word is in the table.
///
/// Scenario: the table of words of §12, read from `docs/spec/kernel.md` as the
/// repository holds it, and the kernel's `WORDS`, each word with its type.
///
/// Expected behavior:
/// - the table read is the one of §12;
/// - no word lacks a type or has two, and no type's word is missing from the
///   table.
#[test]
fn each_word_of_the_table_has_exactly_one_type_and_each_type_s_word_is_in_the_table() {
    let table = spec::table(TEXT).unwrap();

    let faults = faults(&table.rows, WORDS);

    assert_eq!(table.section, "§12");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A word with no type, a word with two, and a type whose word the table lacks are each a
/// fault.
///
/// Scenario: as the kernel's rule that each word of the table of words of §12 has exactly
/// one type reads them, a table of three words, `plane`, `door` and `card`, beside four
/// words of the kernel: `plane` as `Plane`, `door` as `Door` and again as `Gate`, and `hand`
/// as `Hand`.
///
/// Expected behavior:
/// - the faults are asserted whole, three, in this order, each word for word as here:
///   `door` has 2 types in the kernel, `Door`, `Gate`, and a word has one: keep the one that
///   is its meaning. `card` has no type in the kernel: give it one in `WORDS` of
///   `src/shape/mod.rs`. `hand`, the word of `Hand`, is not in the table of words: a word
///   enters the specification first.
#[test]
fn a_word_with_no_type_with_two_and_a_type_whose_word_is_unlisted_are_each_a_fault() {
    let rows: Vec<(String, String)> = ["plane", "door", "card"]
        .iter()
        .map(|word| ((*word).to_owned(), String::new()))
        .collect();
    let words = [
        ("plane", "Plane"),
        ("door", "Door"),
        ("door", "Gate"),
        ("hand", "Hand"),
    ];

    assert_eq!(
        faults(&rows, &words),
        [
            "`door` has 2 types in the kernel, `Door`, `Gate`, and a word has one: keep the one that is its meaning.",
            "`card` has no type in the kernel: give it one in `WORDS` of `src/shape/mod.rs`.",
            "`hand`, the word of `Hand`, is not in the table of words: a word enters the specification first.",
        ]
    );
}
