// SPDX-License-Identifier: Apache-2.0
//! The known findings' trailers and list, past what `known.rs` holds: a
//! trailer with no reason, a key that holds two spaces, a row in no crate,
//! the list's order, and an entry matched by its lint and its key together.

use xtask::context::Context;

use super::{recorded, replayed};
use crate::fake::Fake;

/// A trailer that names an entry and gives no reason admits nothing.
///
/// Scenario: a recorded branch adds the two entries, and its commit carries a
/// `Known-Finding` trailer that names the first and gives nothing after it,
/// and one that names the second and gives the fix's own `<reason>`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with two
///   `KNOWN-001` findings, at `known.toml:20` and at `known.toml:23`;
/// - each says that the `Known-Finding` trailer that names it gives no
///   reason.
#[test]
fn a_trailer_that_names_an_entry_and_gives_no_reason_admits_nothing() {
    let case = include_str!("../cases/known/known-new-no-reason.txt");

    assert_eq!(
        replayed(case),
        ["[KNOWN-001] known.toml:20", "[KNOWN-001] known.toml:23"]
    );
    let (_, _, printed) = recorded(case);
    assert!(printed.iter().all(|line| {
        line.contains("and the `Known-Finding` trailer that names it gives no reason.")
    }));
}

/// The trailer that `KNOWN-001` prints admits the entry it was printed for, though its key holds two spaces in a row.
///
/// Scenario: a recorded branch lists a planted test whose line holds two
/// spaces in a row, with no trailer that names it; then the same branch with
/// the trailer that the first run's fix printed, and a reason.
///
/// Expected behavior:
/// - the first replay gives `KNOWN-001` at `known.toml:21`, whose fix prints
///   the key with its second space escaped;
/// - the second gives no `KNOWN-001`: the printed trailer admits the entry.
#[test]
fn the_printed_trailer_admits_its_entry_though_its_key_holds_two_spaces() {
    let unnamed = replayed(include_str!("../cases/known/known-spaced.txt"));
    let named = replayed(include_str!("../cases/known/known-spaced-named.txt"));

    assert!(
        unnamed.contains(&"[KNOWN-001] known.toml:21".to_owned()),
        "{unnamed:?}"
    );
    let (_, _, printed) = recorded(include_str!("../cases/known/known-spaced.txt"));
    assert!(printed.iter().any(|line| line.contains(
        "`Known-Finding: TEST-017 \"tools/xtask/src/rules/planted/tests.rs: fn \\u0020a_spaced_test_that_asserts_nothing() {}\" <reason>`"
    )));
    assert!(
        !named.iter().any(|head| head.starts_with("[KNOWN-001]")),
        "{named:?}"
    );
}

/// A row whose path lies in no crate is found stale when its stage runs over the whole workspace.
///
/// Scenario: a recorded branch lists under `STRUCT-001` the path
/// `docs/none.rs`, which lies in no crate, with a trailer that admits it; the
/// change to `known.toml` runs `sizes` over the whole workspace.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - its findings open with `[known]` at `known.toml:20`, the row, which
///   matches no finding of `sizes`.
#[test]
fn a_row_whose_path_lies_in_no_crate_is_found_stale_in_a_whole_run() {
    let found = replayed(include_str!("../cases/known/known-row-no-crate.txt"));

    assert_eq!(
        found.first().map(String::as_str),
        Some("[known] known.toml:20")
    );
}

/// The list's reader gives its entries and its faults in the file's order, whatever order their keys sort in.
///
/// Scenario: a list whose table of `TEST-017` holds `b.rs` at line 2, a row
/// with no reason for `z.rs` at line 3, and `a.rs` at line 4; and whose table
/// of `STRUCT-001`, after it, holds a row of size 0 for `c.rs` at line 7 and
/// `b.rs` at line 8; so that neither the tables nor the keys sort in the
/// order of their lines.
///
/// Expected behavior:
/// - the entries are, in order, at lines 2, 4 and 8;
/// - the faults are, in order, at lines 3 and 7.
#[test]
fn the_list_s_reader_gives_entries_and_faults_in_the_file_s_order() {
    let list = xtask::known::list::read(
        "[TEST-017]\n\"b.rs: fn f() {}\" = \"kept\"\n\"z.rs: fn f() {}\" = \" \"\n\"a.rs: fn f() {}\" = \"kept\"\n\n[STRUCT-001]\n\"c.rs\" = { size = 0, reason = \"kept\" }\n\"b.rs\" = { size = 600, reason = \"kept\" }\n",
    );

    let entries: Vec<u32> = list.entries.iter().map(|entry| entry.line).collect();
    let faults: Vec<u32> = list.faults.iter().map(|fault| fault.line).collect();
    assert_eq!(entries, [2, 4, 8]);
    assert_eq!(faults, [3, 7]);
}

/// An entry admits a finding of its own lint alone, though another lint's finding has its key.
///
/// Scenario: outside git, so that the stage `ast-grep` covers every path;
/// `known.toml` lists the line `fn f() {}` of `a.rs` under `TEST-017`, and the
/// line `fn g() {}` under `PORT-001`; the stage reports one `PORT-001` finding,
/// at `a.rs:1`, the line `fn f() {}`.
///
/// Expected behavior:
/// - the `PORT-001` finding is still reported;
/// - each entry is a `[known]` fault, since neither matches a finding of its
///   own lint.
#[test]
fn an_entry_admits_a_finding_of_its_own_lint_alone() {
    let fake = Fake::clean().with_file("/r/a.rs", "fn f() {}\n");
    let context = Context::load(&fake).expect("the fake answers cargo metadata");
    let list = xtask::known::list::read(
        "[TEST-017]\n\"a.rs: fn f() {}\" = \"kept\"\n\n[PORT-001]\n\"a.rs: fn g() {}\" = \"kept\"\n",
    );
    let found = xtask::finding::Finding::new(
        xtask::finding::lints::House::Port001,
        "a.rs",
        1,
        "A slot.",
        "Pass it in.",
    );
    let producer = xtask::known::list::producer("ast-grep").expect("a producer");

    let judged = xtask::known::listed::judge(
        xtask::finding::Outcome::found(vec![found.clone()]),
        &list,
        producer,
        &context,
        &fake,
    );

    assert!(judged.findings.contains(&found));
    let faults: Vec<u32> = judged
        .findings
        .iter()
        .filter(|finding| finding.lint.as_str() == "known")
        .map(|fault| fault.line)
        .collect();
    assert_eq!(faults, [2, 5]);
}
