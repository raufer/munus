// SPDX-License-Identifier: Apache-2.0
//! The workspace's lint table, each lint with a case that must fail: one
//! planted fault for each, in `cases/planted.txt` and `cases/manifest.txt`, the
//! output that clippy, rustdoc and cargo printed for them, and the finding
//! `verify` prints for each, with its fix. A lint added to the root
//! `Cargo.toml`, or a method to `clippy.toml`, fails here until it has a case.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, run};

/// What clippy printed on standard output for the planted crate.
const CLIPPY: &str = include_str!("cases/clippy.txt");
/// What the same run printed on standard error.
const CARGO: &str = include_str!("cases/cargo.txt");
/// What the documentation build printed on standard output.
const RUSTDOC: &str = include_str!("cases/rustdoc.txt");
/// The planted crate's root, `crates/planted/src/lib.rs`.
const PLANTED: &str = include_str!("cases/planted.txt");
/// The planted crate's manifest, `crates/planted/Cargo.toml`.
const MANIFEST: &str = include_str!("cases/manifest.txt");
/// The workspace's manifest, which holds the lint table.
const WORKSPACE: &str = include_str!("../../../../Cargo.toml");
/// Clippy's thresholds and lists.
const CLIPPY_TOML: &str = include_str!("../../../../clippy.toml");

/// One planted fault: the entry of the lint table it proves, the planted
/// line, and the finding that `verify` prints for it.
struct Case {
    holds: &'static str,
    planted: &'static str,
    finding: &'static str,
}

const fn case(holds: &'static str, planted: &'static str, finding: &'static str) -> Case {
    Case {
        holds,
        planted,
        finding,
    }
}

/// Every case, in the order `verify` prints their findings.
const CASES: &[Case] = &[
    case(
        "cargo.unused_dependencies",
        "itoa = \"1.0.19\"",
        "[cargo::unused_dependencies] crates/planted/Cargo.toml:15: Unused dependency `itoa`. — fix: Consider removing the dependency on `itoa`.",
    ),
    case(
        "rust.missing_docs",
        "use std::io::Write;",
        "[missing_docs] crates/planted/src/lib.rs:4: Missing documentation for the crate. — fix: Run `cargo clippy --workspace --all-targets` to read the whole message, and change the code as it says.",
    ),
    case(
        "rustdoc.missing_crate_level_docs",
        "use std::io::Write;",
        "[rustdoc::missing_crate_level_docs] crates/planted/src/lib.rs:4: No documentation found for this crate's top-level module. — fix: Run `cargo doc --workspace --no-deps` to read the whole message, and change the documentation as it says.",
    ),
    case(
        "rust.unsafe_code",
        "unsafe { *bytes.as_ptr() }",
        "[unsafe_code] crates/planted/src/lib.rs:21: Usage of an `unsafe` block. — fix: Run `cargo clippy --workspace --all-targets` to read the whole message, and change the code as it says.",
    ),
    case(
        "rust.missing_docs",
        "pub fn undocumented() {}",
        "[missing_docs] crates/planted/src/lib.rs:24: Missing documentation for a function. — fix: Run `cargo clippy --workspace --all-targets` to read the whole message, and change the code as it says.",
    ),
    case(
        "rust.unfulfilled_lint_expectations",
        "#[expect(clippy::unwrap_used, reason = \"planted\")]",
        "[unfulfilled_lint_expectations] crates/planted/src/lib.rs:28: This lint expectation is unfulfilled. — fix: Run `cargo clippy --workspace --all-targets` to read the whole message, and change the code as it says.",
    ),
    case(
        "clippy.pedantic",
        "pub fn length(text: String) -> usize {",
        "[clippy::needless_pass_by_value] crates/planted/src/lib.rs:35: This argument is passed by value, but not consumed in the function body. — fix: Consider changing the type to `&str`.",
    ),
    case(
        "clippy.allow_attributes",
        "#[allow(dead_code, reason = \"planted\")]",
        "[clippy::allow_attributes] crates/planted/src/lib.rs:39: #[allow] attribute found. — fix: Replace it with `expect`.",
    ),
    case(
        "clippy.allow_attributes_without_reason",
        "#[expect(clippy::panic)]",
        "[clippy::allow_attributes_without_reason] crates/planted/src/lib.rs:47: `expect` attribute without specifying a reason. — fix: Try adding a reason at the end with `, reason = \"..\"`.",
    ),
    case(
        "clippy.wildcard_enum_match_arm",
        "_ => 0,",
        "[clippy::wildcard_enum_match_arm] crates/planted/src/lib.rs:57: Wildcard match will also match any future added variants. — fix: Try `Colour::Green | Colour::Blue`.",
    ),
    case(
        "clippy.match_wildcard_for_single_variants",
        "_ => 0,",
        "[clippy::match_wildcard_for_single_variants] crates/planted/src/lib.rs:66: Wildcard matches only a single variant and will also match any future added variants. — fix: Try `Colour::Blue`.",
    ),
    case(
        "clippy.unwrap_used",
        "value.unwrap()",
        "[clippy::unwrap_used] crates/planted/src/lib.rs:77: Used `unwrap()` on an `Option` value. — fix: Read `cargo clippy --explain unwrap_used`, and change the code as it says.",
    ),
    case(
        "clippy.expect_used",
        "value.expect(\"planted\")",
        "[clippy::expect_used] crates/planted/src/lib.rs:87: Used `expect()` on an `Option` value. — fix: Read `cargo clippy --explain expect_used`, and change the code as it says.",
    ),
    case(
        "clippy.panic",
        "panic!(\"planted\")",
        "[clippy::panic] crates/planted/src/lib.rs:96: `panic` should not be present in production code. — fix: Read `cargo clippy --explain panic`, and change the code as it says.",
    ),
    case(
        "clippy.todo",
        "todo!()",
        "[clippy::todo] crates/planted/src/lib.rs:105: `todo` should not be present in production code. — fix: Read `cargo clippy --explain todo`, and change the code as it says.",
    ),
    case(
        "clippy.unimplemented",
        "unimplemented!()",
        "[clippy::unimplemented] crates/planted/src/lib.rs:114: `unimplemented` should not be present in production code. — fix: Read `cargo clippy --explain unimplemented`, and change the code as it says.",
    ),
    case(
        "clippy.unreachable",
        "unreachable!()",
        "[clippy::unreachable] crates/planted/src/lib.rs:123: Usage of the `unreachable!` macro. — fix: Read `cargo clippy --explain unreachable`, and change the code as it says.",
    ),
    case(
        "clippy.indexing_slicing",
        "values[0]",
        "[clippy::indexing_slicing] crates/planted/src/lib.rs:133: Indexing may panic. — fix: Consider using `.get(n)` or `.get_mut(n)` instead.",
    ),
    case(
        "clippy.string_slice",
        "&text[1..]",
        "[clippy::string_slice] crates/planted/src/lib.rs:143: Indexing into a string may panic if the index is within a UTF-8 character. — fix: Read `cargo clippy --explain string_slice`, and change the code as it says.",
    ),
    case(
        "clippy.fn_params_excessive_bools",
        "pub fn shout(loud: bool) -> u8 {",
        "[clippy::fn_params_excessive_bools] crates/planted/src/lib.rs:148: More than 0 bools in function parameters. — fix: Consider refactoring bools into two-variant enums.",
    ),
    case(
        "clippy.disallowed_methods",
        "Instant::now()",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:155: Use of a disallowed method `std::time::Instant::now`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "SystemTime::now()",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:161: Use of a disallowed method `std::time::SystemTime::now`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "std::thread::sleep(Duration::ZERO);",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:166: Use of a disallowed method `std::thread::sleep`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "std::io::stdout().write_all(b\"planted\\n\");",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:171: Use of a disallowed method `std::io::stdout`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.disallowed_methods",
        "std::io::stderr().write_all(b\"planted\\n\");",
        "[clippy::disallowed_methods] crates/planted/src/lib.rs:176: Use of a disallowed method `std::io::stderr`. — fix: Read `cargo clippy --explain disallowed_methods`, and change the code as it says.",
    ),
    case(
        "clippy.print_stdout",
        "println!(\"planted\");",
        "[clippy::print_stdout] crates/planted/src/lib.rs:181: Use of `println!`. — fix: Read `cargo clippy --explain print_stdout`, and change the code as it says.",
    ),
    case(
        "clippy.print_stderr",
        "eprintln!(\"planted\");",
        "[clippy::print_stderr] crates/planted/src/lib.rs:186: Use of `eprintln!`. — fix: Read `cargo clippy --explain print_stderr`, and change the code as it says.",
    ),
    case(
        "clippy.dbg_macro",
        "dbg!(1)",
        "[clippy::dbg_macro] crates/planted/src/lib.rs:192: The `dbg!` macro is intended as a debugging tool. — fix: Remove the invocation before committing it to a version control system `1`.",
    ),
    case(
        "rustdoc.broken_intra_doc_links",
        "/// Links to [`Nope`].",
        "[rustdoc::broken_intra_doc_links] crates/planted/src/lib.rs:195: Unresolved link to `Nope`. — fix: To escape `[` and `]` characters, add '\\' before them like `\\[` or `\\]`.",
    ),
    case(
        "rustdoc.private_intra_doc_links",
        "/// Links to [`hidden`], which is private.",
        "[rustdoc::private_intra_doc_links] crates/planted/src/lib.rs:198: Public documentation for `private_link` links to private item `hidden`. — fix: Run `cargo doc --workspace --no-deps` to read the whole message, and change the documentation as it says.",
    ),
    case(
        "clippy.pedantic",
        "/// Names an address bare: https://example.org.",
        "[clippy::doc_markdown] crates/planted/src/lib.rs:205: You should put bare URLs between `<`/`>` or make a proper Markdown link. — fix: Try `<https://example.org>`.",
    ),
    case(
        "rustdoc.bare_urls",
        "/// Names an address bare: https://example.org.",
        "[rustdoc::bare_urls] crates/planted/src/lib.rs:205: This URL is not a hyperlink. — fix: Use an automatic link instead.",
    ),
    case(
        "rustdoc.redundant_explicit_links",
        "/// Links to [`Colour`](Colour) twice over.",
        "[rustdoc::redundant_explicit_links] crates/planted/src/lib.rs:208: Redundant explicit link target. — fix: Remove explicit link target `[`Colour`]`.",
    ),
    case(
        "clippy.too_many_lines",
        "pub fn long() -> u32 {",
        "[clippy::too_many_lines] crates/planted/src/lib.rs:216: This function has too many lines (81/80). — fix: Read `cargo clippy --explain too_many_lines`, and change the code as it says.",
    ),
];

mod pooled;

/// Every planted fault is one finding with its fix, and the run exits 1.
///
/// Scenario: a planted crate holds one fault for each lint of the workspace's
/// table and each method of `clippy.toml`; clippy, cargo and rustdoc answer
/// what they printed for it in a real run. The table of cases gives, for each
/// fault, the finding that `verify` prints.
///
/// Expected behavior:
/// - `verify --fast` exits 1;
/// - it prints the finding of each case, with its fix, in the table's order,
///   and nothing else.
#[test]
fn every_planted_fault_is_one_finding_with_its_fix_and_the_run_exits_one() {
    let fake = Fake::clean()
        .answering(
            "cargo clippy",
            Answer::Exits(101, CLIPPY.to_owned(), CARGO.to_owned()),
        )
        .answering("cargo doc", exits(101, RUSTDOC));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let expected: Vec<&str> = CASES
        .iter()
        .chain(pooled::CASES)
        .map(|case| case.finding)
        .collect();
    assert_eq!(run.out, expected);
}

/// Each case's finding points at its planted line.
///
/// Scenario: the table of cases, each with the line it plants and its finding,
/// and the planted crate's root and manifest. What varies is the case.
///
/// Expected behavior:
/// - for each case, the line that its finding names, in the planted root or
///   in the planted manifest, holds the fault that the case plants.
#[test]
fn each_case_s_finding_points_at_its_planted_line() {
    for case in CASES.iter().chain(pooled::CASES) {
        let (head, _) = case
            .finding
            .split_once(": ")
            .expect("a finding has a place");
        let (path, line) = head
            .split_once("] ")
            .and_then(|(_, place)| place.rsplit_once(':'))
            .expect("a place is a path and a line");
        let text = if path.ends_with("Cargo.toml") {
            MANIFEST
        } else {
            PLANTED
        };
        let index: usize = line.parse().expect("a line is a number");
        let planted = text.lines().nth(index - 1).unwrap_or_default();
        assert!(
            planted.contains(case.planted),
            "{}: {planted}",
            case.finding
        );
    }
}

/// Every entry of the workspace's lint table, as `<tool>.<lint>`.
fn table() -> Vec<String> {
    let mut tool = None;
    let mut entries = Vec::new();
    for line in WORKSPACE.lines().map(str::trim) {
        if line.starts_with('[') {
            tool = line
                .strip_prefix("[workspace.lints.")
                .and_then(|rest| rest.strip_suffix(']'))
                .map(str::to_owned);
        } else if let (Some(tool), Some((name, _)), false) =
            (&tool, line.split_once('='), line.starts_with('#'))
        {
            entries.push(format!("{tool}.{}", name.trim()));
        }
    }
    entries
}

/// Every lint of the table has a case that must fail, and every case a lint.
///
/// Scenario: the entries of the lint table of the root `Cargo.toml`, as
/// `<tool>.<lint>`, and the table of cases, each with the entry it proves.
///
/// Expected behavior:
/// - the lint table holds more than 20 entries;
/// - each entry is proved by a case;
/// - each case proves an entry of the table.
#[test]
fn every_lint_of_the_table_has_a_case_that_must_fail_and_every_case_a_lint() {
    let entries = table();
    assert!(entries.len() > 20, "{entries:?}");

    for entry in &entries {
        assert!(
            CASES.iter().any(|case| case.holds == entry.as_str()),
            "`{entry}` has no case that must fail"
        );
    }
    for case in CASES {
        assert!(
            entries.iter().any(|entry| entry == case.holds),
            "the case of `{}` proves no lint of the table",
            case.holds
        );
    }
}

/// Every disallowed method has a case that must fail.
///
/// Scenario: the methods that `clippy.toml` disallows, read by their `path`,
/// and the table of cases.
///
/// Expected behavior:
/// - `clippy.toml` disallows forty methods: five of the standard library and
///   thirty-five calls of Postgres's driver;
/// - for each, a case's finding says that the method is a disallowed one.
#[test]
fn every_disallowed_method_has_a_case_that_must_fail() {
    let methods: Vec<&str> = CLIPPY_TOML
        .lines()
        .filter_map(|line| line.split_once("path = \"")?.1.split_once('"'))
        .map(|(path, _)| path)
        .collect();
    assert_eq!(methods.len(), 40);

    for method in methods {
        let named = format!("Use of a disallowed method `{method}`.");
        assert!(
            CASES
                .iter()
                .chain(pooled::CASES)
                .any(|case| case.finding.contains(&named)),
            "`{method}` has no case that must fail"
        );
    }
}
