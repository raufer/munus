// SPDX-License-Identifier: Apache-2.0
//! The stages of `xtask/src/rules`, each with a case that must fail: a crate
//! that does not inherit the workspace's lints, the sizes, the structural
//! rules, a comment that silences one, the time allowance, and the compiler's
//! pin in its one home.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, MANIFEST, TOOLCHAIN, exits, run, tool_lines, toolchain};
use crate::known::recorded;

/// What ast-grep printed for the planted crate of `cases/planted.txt`.
const AST_GREP: &str = include_str!("cases/ast-grep.txt");
/// The planted crate's root, which `AST_GREP` points into.
const PLANTED: &str = include_str!("cases/planted.txt");
/// What clippy printed on standard error for a crate with no `[lints]`.
const INHERITANCE: &str = include_str!("cases/inheritance.txt");

const SRC: &str = "/r/tools/xtask/src";

/// The rule by which `TEST-017` and the facts of `known` read
/// `#[should_panic]` as an assertion, each line trimmed: the attribute's own
/// name, or a name among `cfg_attr`'s own arguments.
const SHOULD_PANIC: [&str; 7] = [
    "has:",
    "kind: attribute",
    "any:",
    "- has: { kind: identifier, regex: ^should_panic$ }",
    "- all:",
    "- has: { kind: identifier, regex: ^cfg_attr$ }",
    "- has: { field: arguments, has: { kind: identifier, regex: ^should_panic$ } }",
];

/// Whether `text` holds the lines of `SHOULD_PANIC` in a row, each trimmed.
fn reads_should_panic(text: &str) -> bool {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    lines
        .windows(SHOULD_PANIC.len())
        .any(|run| run == SHOULD_PANIC)
}

#[test]
fn test_017_and_the_facts_of_known_read_should_panic_by_one_text() {
    let test_017 = include_str!("../../src/rules/ast-grep/rules/test-017.yml");

    assert!(reads_should_panic(test_017), "TEST-017");
    assert!(
        reads_should_panic(xtask::known::facts::RULES),
        "rust-oracle"
    );
    assert!(!reads_should_panic(
        &test_017.replace("^cfg_attr$", "^cfg$")
    ));
}

/// How the facts of `known` find a test's attribute, each line trimmed: the
/// size rule's docstrings stand above the same tests.
const TEST_ATTRIBUTE: [&str; 6] = [
    "follows:",
    "stopBy:",
    "not:",
    "any: [{ kind: attribute_item }, { kind: line_comment }, { kind: block_comment }]",
    "kind: attribute_item",
    r"regex: ^#\[([A-Za-z0-9_]+::)*test(\((?s:.*)\))?\]$",
];

/// Whether `text` holds the lines of `TEST_ATTRIBUTE` in a row, each trimmed.
fn reads_a_test(text: &str) -> bool {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    lines
        .windows(TEST_ATTRIBUTE.len())
        .any(|run| run == TEST_ATTRIBUTE)
}

/// The size rule reads a test by the text by which the facts of `known` read
/// one.
///
/// Scenario: the rule by which the size rule finds a test's docstring, the
/// rules by which `TEST-016` reads the facts of tests, and the size rule's
/// with a test's attribute read otherwise.
///
/// Expected behavior:
/// - the size rule holds the lines that find a test's attribute;
/// - the facts' rules hold the same lines;
/// - the size rule with another attribute does not.
#[test]
fn the_size_rule_and_the_facts_of_known_read_a_test_by_one_text() {
    let docstrings = xtask::rules::size::DOCSTRINGS;

    assert!(reads_a_test(docstrings), "sizes");
    assert!(reads_a_test(xtask::known::facts::RULES), "rust-test");
    assert!(!reads_a_test(&docstrings.replace(")*test(", ")*tests(")));
}

#[test]
fn a_crate_with_no_lints_is_refused_by_cargo_s_own_lint() {
    let fake = Fake::clean().answering(
        "cargo clippy",
        Answer::Exits(101, String::new(), INHERITANCE.to_owned()),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[cargo::missing_lints_inheritance] crates/stray/Cargo.toml:1: Missing `[lints]` to inherit `[workspace.lints]`. — fix: To inherit `workspace.lints, add the lines that `cargo check --workspace` shows under help."
        ]
    );
}

#[test]
fn a_crate_whose_own_lints_do_not_inherit_is_refused() {
    let manifest = "[package]\nname = \"xtask\"\n\n[lints]\n";
    let fake = Fake::clean().with_file(MANIFEST, manifest);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[LINTS-001] tools/xtask/Cargo.toml:4: The crate's `[lints]` do not inherit the workspace's, so no lint of the workspace reaches its code. — fix: Make the crate's `[lints]` table hold `workspace = true` and nothing else."
        ]
    );
}

#[test]
fn a_file_past_500_lines_and_a_folder_past_15_modules_are_found() {
    let mut fake = Fake::clean().with_file(&format!("{SRC}/big.rs"), &"// x\n".repeat(501));
    for index in 1..=16 {
        fake = fake.with_file(&format!("{SRC}/many/m{index:02}.rs"), "// x\n");
    }
    let fake = fake.with_file(&format!("{SRC}/many/mod.rs"), "// x\n");

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[STRUCT-001] tools/xtask/src/big.rs:501: The file holds 501 lines, and a file holds at most 500. — fix: Split the file by concern into modules of at most 500 lines each, and move each module's tests with it.",
            "[STRUCT-006] tools/xtask/src/many/mod.rs:1: The folder `tools/xtask/src/many` holds 16 modules, and a folder holds at most 15. — fix: Group related modules into a folder of their own, so that each folder holds at most 15.",
        ]
    );
}

/// The planted file of a crate's tests: tests with docstrings, under one
/// attribute or several, and doc comments that are no test's docstring.
const TESTED: &str = include_str!("cases/sizes/tested.txt");
/// What a real ast-grep answered when asked, by the rule of a test's
/// docstring, of `TESTED` with lines added after it: its command line, the
/// rule's text among it, and the 13 lines of the tests' docstrings it found.
const DOCSTRINGS: &str = include_str!("cases/sizes/docstrings.txt");
/// The lines of `TESTED` that count: its 92, less its tests' docstrings.
const COUNTED: usize = 79;

/// Returns the machine whose crate holds `text` at `src/tested.rs`, and whose
/// ast-grep answers as `DOCSTRINGS` recorded when it is asked by that rule's
/// text, and prints nothing otherwise.
fn tested(text: &str) -> Fake {
    let (fake, _, _) = recorded(DOCSTRINGS);
    fake.with_file(&format!("{SRC}/tested.rs"), text)
}

/// A file of 500 lines besides its tests' docstrings fits.
///
/// Scenario: a crate's file of 513 lines: a file of tests whose docstrings
/// hold 13 lines, and comments after it up to 500 lines that count; ast-grep
/// finds the docstrings' lines as it found them in a real run.
///
/// Expected behavior:
/// - `verify --fast` exits clean and prints no finding;
/// - ast-grep was asked for the tests' docstrings once, of that file alone.
#[test]
fn a_file_of_500_lines_besides_its_tests_docstrings_fits() {
    let fake = tested(&format!("{TESTED}{}", "// x\n".repeat(500 - COUNTED)));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, Vec::<String>::new());
    let asked = fake.lines("id: test-docstring");
    assert_eq!(asked.len(), 1);
    assert!(
        asked[0].ends_with("--json=stream tools/xtask/src/tested.rs"),
        "{asked:?}"
    );
}

/// One line more than 500, besides its tests' docstrings, is the finding.
///
/// Scenario: the same file of tests as when it fits, with one comment more
/// after it: 514 lines, of which 501 count.
///
/// Expected behavior:
/// - `verify --fast` gives one `STRUCT-001` finding, at the file's 514th line,
///   the first past 500 that counts, which says the 501 lines it counted and
///   the 13 of the docstrings that it did not.
#[test]
fn one_line_more_than_500_besides_the_tests_docstrings_is_the_finding() {
    let fake = tested(&format!("{TESTED}{}", "// x\n".repeat(501 - COUNTED)));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[STRUCT-001] tools/xtask/src/tested.rs:514: The file holds 501 lines, not counting the 13 lines of its tests' docstrings, and a file holds at most 500. — fix: Split the file by concern into modules of at most 500 lines each, and move each module's tests with it."
        ]
    );
}

/// The doc of a helper beside the tests counts, so it can push a file past
/// 500 lines.
///
/// Scenario: the same file of tests, with comments after it up to 498 lines
/// that count, then a helper whose doc is two `///` lines: 501 lines that
/// count, and 499 without the helper's doc.
///
/// Expected behavior:
/// - `verify --fast` gives one `STRUCT-001` finding, at the helper, the first
///   line past 500 that counts, which says the 501 lines it counted and the
///   13 of the tests' docstrings that it did not.
#[test]
fn a_file_pushed_past_500_lines_by_a_helper_s_doc_is_the_finding() {
    let text = format!(
        "{TESTED}{}/// A helper's doc.\n/// Its second line.\nfn pushed() {{}}\n",
        "// x\n".repeat(498 - COUNTED)
    );
    let fake = tested(&text);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[STRUCT-001] tools/xtask/src/tested.rs:514: The file holds 501 lines, not counting the 13 lines of its tests' docstrings, and a file holds at most 500. — fix: Split the file by concern into modules of at most 500 lines each, and move each module's tests with it."
        ]
    );
}

/// A file of tests with no docstring counts every line, as it did.
///
/// Scenario: the same file of tests with every `///` line taken out, and
/// comments after it up to 501 lines; ast-grep finds no docstring in it, as
/// it found none in a real run.
///
/// Expected behavior:
/// - `verify --fast` gives one `STRUCT-001` finding, at line 501, which says
///   the 501 lines it counted and names no docstring.
#[test]
fn a_file_of_tests_with_no_docstring_counts_every_line_as_it_did() {
    let bare: String = TESTED
        .lines()
        .filter(|line| !line.trim_start().starts_with("///"))
        .flat_map(|line| [line, "\n"])
        .collect();
    let added = "// x\n".repeat(501 - bare.lines().count());
    let fake = Fake::clean().with_file(&format!("{SRC}/tested.rs"), &format!("{bare}{added}"));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[STRUCT-001] tools/xtask/src/tested.rs:501: The file holds 501 lines, and a file holds at most 500. — fix: Split the file by concern into modules of at most 500 lines each, and move each module's tests with it."
        ]
    );
}

/// A file past 500 lines whose tests' docstrings cannot be found is a tool
/// failure, never a file that fits.
///
/// Scenario: the same file of tests as when it fits, 513 lines, on a machine
/// where ast-grep is not on `PATH`.
///
/// Expected behavior:
/// - `verify --fast` exits 2 and prints no finding;
/// - its one tool line says that `ast-grep` was not found, with how to
///   install its pinned version.
#[test]
fn a_long_file_whose_docstrings_cannot_be_found_is_a_tool_failure() {
    let fake = tested(&format!("{TESTED}{}", "// x\n".repeat(500 - COUNTED)))
        .answering("id: test-docstring", Answer::Missing);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `ast-grep` failed: The program `ast-grep` was not found on `PATH`. — fix: Install it with `cargo install --locked ast-grep --version 0.51.3`."
        ]
    );
}

#[test]
fn each_structural_rule_finds_its_planted_fault_once() {
    let fake = Fake::clean().answering("ast-grep scan", exits(1, AST_GREP));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PORT-001] crates/planted/src/lib.rs:212: A global slot holds state that a caller cannot pass in, so a test cannot see or reset it. — fix: Pass the value in as a parameter, or as a field of the one value that holds the ports.",
            "[LINTS-002] crates/planted/src/lib.rs:302: An inner `allow` silences the lint for the whole module, and names no place where it fires. — fix: Remove it, and put `#[expect(lint, reason = \"...\")]` on the item where the lint fires.",
            "[TEST-017] crates/planted/src/lib.rs:318: The test asserts nothing, so it passes whatever the code does. — fix: Assert the value that the code produces with `assert_eq!`, `assert_ne!`, `assert!` or `assert_matches!`, in the test's own body.",
            "[TEST-002] crates/planted/src/lib.rs:324: A unit test names the file system, the network, a process or the environment, so its result depends on the machine. — fix: Pass what the code reaches in as a port, as one value, and give the test a fake of it.",
        ]
    );
    for (line, planted) in [
        (212, "pub static RAN"),
        (302, "#![allow("),
        (318, "fn a_test_that_only_runs_the_code()"),
        (324, "std::fs::read_to_string"),
    ] {
        let text = PLANTED.lines().nth(line - 1).unwrap_or_default();
        assert!(text.contains(planted), "{line}: {text}");
    }
    let scans = fake.lines("ast-grep scan --config");
    assert_eq!(
        scans,
        [
            "ast-grep scan --config tools/xtask/src/rules/ast-grep/sgconfig.yml --json=stream tools/xtask"
        ]
    );
}

/// The planted module of the comment check, `crates/planted/src/suppressed.rs`.
const SUPPRESSED: &str = include_str!("cases/suppressed.txt");
/// What the structural rules' scan printed for it: every rule silenced.
const SUPPRESSED_SCAN: &str = include_str!("cases/suppressed-scan.txt");
/// The comments that `ast-grep run` listed in it.
const COMMENTS: &str = include_str!("cases/comments.txt");

#[test]
fn each_comment_that_silences_a_structural_rule_is_lints_002_whatever_it_names() {
    let fake = Fake::clean()
        .answering("ast-grep scan", exits(0, SUPPRESSED_SCAN))
        .answering("ast-grep run", exits(0, COMMENTS));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let planted = [
        (1, "// ast-grep-ignore: PORT-001"),
        (13, "    // ast-grep-ignore: TEST-017"),
        (17, "// ast-grep-ignore: TEST-017, LINTS-002"),
        (20, "    /* ast-grep-ignore: TEST-017 */"),
        (24, "    // ast-grep-ignore"),
        (28, "    /// ast-grep-ignore: TEST-017 the reason"),
    ];
    let expected: Vec<String> = planted
        .iter()
        .map(|(line, _)| format!("[LINTS-002] crates/planted/src/suppressed.rs:{line}: The comment silences a structural rule with `ast-grep-ignore`, and no stage judges its reason where it sits. — fix: Remove the comment, and fix the finding it silences, or record the finding in `known.toml` with its reason."))
        .collect();
    assert_eq!(run.out, expected);
    for (line, comment) in planted {
        let text = SUPPRESSED.lines().nth(line - 1).unwrap_or_default();
        assert!(text.contains(comment), "{line}: {text}");
    }
    assert_eq!(
        fake.lines("ast-grep run"),
        ["ast-grep run --lang rust --kind line_comment, block_comment --json=stream tools/xtask"]
    );
}

#[test]
fn crates_whose_comments_silence_nothing_or_that_hold_none_pass() {
    let prose = r#"{"text":"// A comment that names ast-grep-ignore in its prose silences nothing.","range":{"start":{"line":31,"column":4}},"file":"crates/planted/src/suppressed.rs"}"#;
    for answer in [exits(0, prose), exits(1, "")] {
        let fake = Fake::clean().answering("ast-grep run", answer);

        let run = run("verify --fast", &fake);

        assert_eq!(run.exit, Exit::Clean);
        assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
    }
}

#[test]
fn a_comment_listing_that_fails_is_ast_grep_s_failure() {
    let broken = Answer::Exits(
        1,
        String::new(),
        "ERROR: missing-folder: No such file or directory (os error 2)\n".to_owned(),
    );
    let fake = Fake::clean().answering("ast-grep run", broken);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    let lines = tool_lines(&run.err);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with(
        "tool `ast-grep` failed: `ast-grep run` ended with code 1 and reported no finding. It printed: ERROR: missing-folder: No such file or directory (os error 2)."
    ));
}

#[test]
fn a_rule_without_a_case_that_must_fail_and_a_case_that_fails_are_found() {
    let rules = "/r/tools/xtask/src/rules/ast-grep";
    let fake = Fake::clean()
        .with_file(&format!("{rules}/rules/port-001.yml"), "id: PORT-001\n")
        .with_file(
            &format!("{rules}/tests/port-001-test.yml"),
            "id: PORT-001\nvalid:\n  - |\n    const A: u8 = 1;\n",
        )
        .answering(
            "ast-grep test",
            exits(4, "FAIL TEST-017  ..M\nPASS PORT-001  .\n"),
        );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[ast-grep] tools/xtask/src/rules/ast-grep/rules/port-001.yml:1: The rule has no case that must fail in `tools/xtask/src/rules/ast-grep/tests/port-001-test.yml`. — fix: Write `tools/xtask/src/rules/ast-grep/tests/port-001-test.yml` with the rule's `id`, and at least one case under `invalid:` that the rule must match.",
            "[ast-grep] tools/xtask/src/rules/ast-grep/tests/test-017-test.yml:1: The cases of `TEST-017` do not hold: 0 case(s) that must pass are matched, and 1 case(s) that must fail are not. — fix: Run `ast-grep test --config tools/xtask/src/rules/ast-grep/sgconfig.yml --skip-snapshot-tests` to read which, and correct the rule or the case.",
        ]
    );
}

/// A report in which one test took `seconds`.
fn report(seconds: &str) -> String {
    format!(
        r#"<testsuites><testsuite name="xtask"><testcase name="finding::tests::slow" classname="xtask" time="{seconds}"/><testcase name="finding::tests::quick" classname="xtask" time="0.004"/></testsuite></testsuites>"#
    )
}

const FINDING_RS: &str = "/r/tools/xtask/src/finding.rs";
const SLOW_SOURCE: &str = "//! A module.\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn slow() {\n        assert!(true);\n    }\n}\n";

#[test]
fn a_test_past_4_seconds_alone_too_is_found_at_its_function() {
    let fake = Fake::clean()
        .with_file("/r/target/nextest/verify/junit.xml", &report("5.210"))
        .with_file("/r/target/nextest/verify-alone/junit.xml", &report("5.180"))
        .with_file(FINDING_RS, SLOW_SOURCE);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[TEST-027] tools/xtask/src/finding.rs:6: The test `finding::tests::slow` took 5.21 s, and 5.18 s timed again alone, past the 4 s a test may take. — fix: Make the test faster: pass the clock in as a parameter, wait on no real time, and do the work it repeats once."
        ]
    );
    let alone = fake.lines("--profile verify-alone");
    assert_eq!(alone.len(), 1);
    assert!(alone[0].starts_with(
        "cargo nextest run -p xtask -E binary_id(=xtask) & test(=finding::tests::slow) --profile verify-alone"
    ));
}

#[test]
fn a_test_past_4_seconds_that_fits_alone_passes() {
    let fake = Fake::clean()
        .with_file("/r/target/nextest/verify/junit.xml", &report("4.300"))
        .with_file("/r/target/nextest/verify-alone/junit.xml", &report("0.900"))
        .with_file(FINDING_RS, SLOW_SOURCE);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(fake.lines("--profile verify-alone").len(), 1);
}

#[test]
fn doctor_reads_the_compiler_s_pin_from_the_toolchain_file_and_finds_a_change() {
    let fake = Fake::clean().with_file(TOOLCHAIN, &toolchain("1.99.0"));

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] rust-toolchain.toml:3: `rustc --version` reports 1.100.0, and the pin is 1.99.0. — fix: Run without a toolchain override, such as `cargo +<toolchain>`, `RUSTUP_TOOLCHAIN` or `rustup override`, so that rustup runs the toolchain that `rust-toolchain.toml` names; install it with `rustup toolchain install 1.99.0` if it is missing. Or set `channel` in `rust-toolchain.toml` to 1.100.0 in the change that moves the toolchain to it."
        ]
    );
}

#[test]
fn doctor_finds_a_toolchain_file_with_no_channel_and_a_compiler_pinned_elsewhere() {
    let manifest = "[package]\nname = \"xtask\"\n\n[package.metadata.pins]\nrustc = \"1.100.0\"\n";
    let metadata = r#"{"packages":[{"name":"xtask","manifest_path":"/r/tools/xtask/Cargo.toml","metadata":{"pins":{"rustc":"1.100.0","ast-grep":"0.51.3","cargo-nextest":"0.9.152","uv":"0.13.6","reuse":"6.3.0","cargo-deny":"0.21.0","cargo-shear":"1.14.0","jscpd":"5.4.3","zizmor":"1.32.0","betterleaks":"1.10.0"}}}],"workspace_root":"/r","target_directory":"/r/target","version":1}"#;
    let fake = Fake::clean()
        .answering("cargo metadata", exits(0, metadata))
        .with_file(MANIFEST, manifest)
        .with_file(
            TOOLCHAIN,
            "[toolchain]\ncomponents = [\"clippy\"]\ntargets = [\"wasm32v1-none\"]\n",
        );

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] rust-toolchain.toml:1: The tool `rustc` has no pin. — fix: Add `channel = \"<version>\"` under `[toolchain]` in `rust-toolchain.toml`, with the version that it reports in use.",
            "[PIN-001] tools/xtask/Cargo.toml:5: The pin `rustc` names no tool that `doctor` reads from `[package.metadata.pins]`. — fix: Remove the pin: the compiler's pin is `channel` in `rust-toolchain.toml`.",
        ]
    );
}
