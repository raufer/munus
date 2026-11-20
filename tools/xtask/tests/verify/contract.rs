// SPDX-License-Identifier: Apache-2.0
//! The contract: the exit codes, the one format of a finding, a failed tool,
//! `doctor`, and a stage that a later piece registers. The fake machine is
//! outside a git repository here, so every stage runs.

use xtask::context::Context;
use xtask::finding::{Exit, Finding, Outcome};
use xtask::render::Format;
use xtask::stage::{Kind, Scope, Stage};
use xtask::stages::graph::Graph;
use xtask::system::System;

use crate::fake::{Answer, Fake, MANIFEST, exits, heads, manifest, metadata, run, tool_lines};

#[test]
fn verify_on_a_clean_tree_exits_zero_and_prints_no_finding() {
    let fake = Fake::clean();

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, Vec::<String>::new());
    assert!(run.err.iter().all(|line| line.starts_with("note: ")));
    assert!(
        fake.ran("uv run --locked pytest"),
        "the one model with a project is tested"
    );
}

const CLIPPY: &str = r#"{"reason":"compiler-message","target":{"src_path":"/r/tools/xtask/src/lib.rs"},"message":{"level":"error","code":{"code":"clippy::map_identity"},"message":"unnecessary map of the identity function","spans":[{"file_name":"tools/xtask/src/lib.rs","line_start":11,"is_primary":true}],"children":[{"level":"help","message":"remove the call to `map`","spans":[]}]}}"#;
const RUSTDOC: &str = r#"{"reason":"compiler-message","target":{},"message":{"level":"error","code":{"code":"rustdoc::broken_intra_doc_links"},"message":"unresolved link to `Nope`","spans":[{"file_name":"tools/xtask/src/stage.rs","line_start":4,"is_primary":true}],"children":[]}}"#;
const NEXTEST_REPORT: &str = r#"<testsuite><testcase name="tests::fails" classname="xtask"><failure message="panicked">thread 'tests::fails' (7) panicked at tools/xtask/src/finding.rs:27:9:
assertion failed: false</failure></testcase></testsuite>"#;
const PYTEST_REPORT: &str = r#"<testcase classname="tests.test_a" name="test_planted" file="tests/test_a.py" line="3"><failure message="assert 1 == 2">tests/test_a.py:5: AssertionError</failure></testcase>"#;

fn faulty() -> Fake {
    Fake::clean()
        .answering(
            "cargo fmt",
            exits(1, "Diff in /r/tools/xtask/src/main.rs:3:\n-a\n+b\n"),
        )
        .answering("cargo clippy", exits(101, CLIPPY))
        .answering("cargo doc", exits(101, RUSTDOC))
        .answering(
            "reuse lint",
            exits(1, "/r/tools/xtask/src/planted.rs: no license identifier\n"),
        )
        .answering("nextest run", exits(100, ""))
        .with_file("/r/target/nextest/verify/junit.xml", NEXTEST_REPORT)
        .answering(
            "cargo test --doc",
            exits(
                101,
                "---- tools/xtask/src/finding.rs - finding::Finding::new (line 33) stdout ----\n",
            ),
        )
        .answering("models-reference.xml", exits(1, ""))
        .with_file("/r/target/xtask/pytest/models-reference.xml", PYTEST_REPORT)
}

#[test]
fn a_fault_for_each_stage_exits_one_with_one_line_each_in_the_format() {
    let run = run("verify", &faulty());

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        heads(&run.out),
        [
            "[pytest] models/reference/tests/test_a.py:5",
            "[nextest] tools/xtask/src/finding.rs:27",
            "[doctest] tools/xtask/src/finding.rs:33",
            "[clippy::map_identity] tools/xtask/src/lib.rs:11",
            "[rustfmt] tools/xtask/src/main.rs:3",
            "[reuse] tools/xtask/src/planted.rs:1",
            "[rustdoc::broken_intra_doc_links] tools/xtask/src/stage.rs:4",
        ]
    );
    for line in &run.out {
        let (_, fix) = line
            .split_once(" — fix: ")
            .expect("every finding carries its fix");
        assert!(
            fix.ends_with('.') && fix.starts_with(char::is_uppercase),
            "{line}"
        );
    }
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

#[test]
fn a_missing_tool_alone_exits_two_and_names_the_tool() {
    let fake = Fake::clean().answering("uv run", Answer::Missing);

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `uv` failed: The program `uv` was not found on `PATH`. — fix: Install `uv` 0.13.6, and put it on `PATH`."
        ]
    );
}

#[test]
fn a_missing_cargo_is_named_as_cargo_with_the_toolchain_s_fix() {
    let fake = Fake::clean().answering("nextest run", Answer::Missing);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `cargo` failed: The program `cargo` was not found on `PATH`. — fix: Install the Rust toolchain with `rustup`, and put `cargo` on `PATH`."
        ]
    );
}

#[test]
fn a_cargo_command_that_cargo_lacks_is_a_tool_not_installed() {
    let broken = Answer::Exits(
        101,
        String::new(),
        "error: no such command: `nextest`\n\nhelp: find a package\n".to_owned(),
    );
    let fake = Fake::clean().answering("nextest run", broken);

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `cargo-nextest` failed: `cargo nextest run` is not a command that cargo has, so `cargo-nextest` is not installed. — fix: Install it with `cargo install --locked cargo-nextest --version 0.9.152`."
        ]
    );
}

#[test]
fn a_tool_that_crashes_without_a_finding_exits_two_with_its_last_error() {
    let broken = Answer::Exits(
        2,
        String::new(),
        "Using CPython\nerror: No interpreter found for Python >=3.15\n".to_owned(),
    );
    let fake = Fake::clean().answering("models-reference.xml", broken);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    let lines = tool_lines(&run.err);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with(
        "tool `uv` failed: `uv run` ended with code 2 and reported no finding. It printed: error: No interpreter found for Python >=3.15. — fix: Run `uv run --locked pytest -q"
    ));
}

#[test]
fn a_finding_and_a_broken_tool_exit_one_and_both_are_reported() {
    let broken = Answer::Exits(
        101,
        String::new(),
        "error: no such command: `nextest`\n".to_owned(),
    );
    let fake = Fake::clean()
        .answering(
            "cargo fmt",
            exits(1, "Diff in /r/tools/xtask/src/main.rs:3:\n"),
        )
        .answering("nextest run", broken);

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(heads(&run.out), ["[rustfmt] tools/xtask/src/main.rs:3"]);
    let lines = tool_lines(&run.err);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with("tool `cargo-nextest` failed:"));
}

#[test]
fn fast_runs_the_lints_alone_and_tests_runs_the_tests_alone() {
    let fake = Fake::clean();
    assert_eq!(run("verify --fast", &fake).exit, Exit::Clean);
    assert!(fake.ran("cargo clippy") && !fake.ran("nextest run") && !fake.ran("uv run"));

    let fake = Fake::clean();
    assert_eq!(run("verify --tests", &fake).exit, Exit::Clean);
    assert!(!fake.ran("cargo clippy") && fake.ran("nextest run") && fake.ran("cargo test --doc"));
}

#[test]
fn json_renders_the_same_findings_one_object_a_line() {
    let run = run("verify --format json", &faulty());

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out.len(), 7);
    let first: serde_json::Value = serde_json::from_str(&run.out[0]).expect("each line is JSON");
    assert_eq!(first["lint"], "pytest");
    assert_eq!(first["line"], 5);
}

#[test]
fn a_command_line_that_cannot_be_read_exits_two_with_the_usage() {
    let run = run("verify --slow", &Fake::clean());

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(tool_lines(&run.err).len(), 1);
    assert!(run.err[0].contains("`verify` takes no argument `--slow`."));
}

#[test]
fn doctor_exits_zero_when_every_tool_is_as_pinned() {
    let run = run("doctor", &Fake::clean());

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, Vec::<String>::new());
}

#[test]
fn doctor_finds_a_changed_pin_at_its_line_with_the_fix() {
    let fake = Fake::clean()
        .answering("cargo metadata", exits(0, &metadata("0.13.5")))
        .with_file(MANIFEST, &manifest("0.13.5"));

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] tools/xtask/Cargo.toml:7: `uv --version` reports 0.13.6, and the pin is 0.13.5. — fix: Install `uv` 0.13.5, and put it on `PATH`. Or set the pin to 0.13.6 in the change that moves the tool to it."
        ]
    );
}

#[test]
fn doctor_exits_two_when_a_pinned_tool_is_missing() {
    let fake = Fake::clean().answering("nextest --version", Answer::Missing);

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(tool_lines(&run.err).len(), 1);
    assert!(run.err[0].starts_with("tool `cargo-nextest` failed:"));
}

/// A stage that a later piece might add: it plants one finding.
struct Planted(&'static str);

impl Stage for Planted {
    fn name(&self) -> &'static str {
        self.0
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn run(&self, _context: &Context, _system: &dyn System) -> Outcome {
        Outcome::found(vec![Finding::new(
            "FAKE-001",
            "crates/planted.rs",
            3,
            "a planted fault was found",
            "remove the planted fault",
        )])
    }
}

#[test]
fn a_stage_registered_beside_the_standard_ones_is_run_and_reported() {
    let fake = Fake::clean();
    let context = Context::load(&fake).expect("the fake answers cargo metadata");
    let mut stages = xtask::stages::standard(&context, &Graph::read(&context, &fake));
    stages.push(Box::new(Planted("planted")));
    let (mut out, mut err) = (Vec::new(), Vec::new());

    let exit = xtask::verify(
        &stages,
        Scope::All,
        Format::Text,
        &context,
        &fake,
        &mut out,
        &mut err,
    );

    assert_eq!(exit, Exit::Findings);
    assert_eq!(
        String::from_utf8_lossy(&out),
        "[FAKE-001] crates/planted.rs:3: A planted fault was found. — fix: Remove the planted fault.\n"
    );
    assert!(String::from_utf8_lossy(&err).contains("note: `planted` ran in"));
}

/// What clippy and rustdoc printed for a syntax error, a message with no code;
/// rustdoc adds a summary with neither a place nor a code.
const SYNTAX: &str = r#"{"reason":"compiler-message","target":{"src_path":"/r/tools/xtask/src/main.rs"},"message":{"level":"error","code":null,"message":"unknown start of token: \\","spans":[{"file_name":"tools/xtask/src/main.rs","line_start":31,"is_primary":true}],"children":[]}}"#;
const ABORTED: &str = r#"{"reason":"compiler-message","target":{"src_path":"/r/tools/xtask/src/main.rs"},"message":{"level":"error","code":null,"message":"Compilation failed, aborting rustdoc","spans":[],"children":[]}}"#;

#[test]
fn a_syntax_error_that_clippy_and_rustdoc_both_report_is_one_line_under_one_id() {
    let fake = Fake::clean()
        .answering("cargo clippy", exits(101, &format!("{SYNTAX}\n{SYNTAX}")))
        .answering("cargo doc", exits(101, &format!("{SYNTAX}\n{ABORTED}")));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[rustc] tools/xtask/src/main.rs:31: Unknown start of token: \\. — fix: Run `cargo clippy --workspace --all-targets` to read the whole message, and change the code as it says."
        ]
    );
}

/// What `cargo fmt --check` printed on standard error for a module that does
/// not parse, and what clippy and rustdoc printed for it, cut to the fields
/// that are read; the repository's root is written `/r`.
const UNPARSED_FMT: &str = "error: unknown start of token: \\\n  --> /r/tools/xtask/src/stages/doc.rs:30:39\n   |\n30 |         let tool = Tool::new(\"cargo\", \\&CARGO_INSTALL);\n   |                                       ^\n\nError writing files: failed to resolve mod `doc`: cannot parse /r/tools/xtask/src/stages/doc.rs\n";
const UNPARSED: &str = r#"{"reason":"compiler-message","target":{"src_path":"/r/tools/xtask/src/lib.rs"},"message":{"level":"error","code":null,"message":"unknown start of token: \\","spans":[{"file_name":"tools/xtask/src/stages/doc.rs","line_start":30,"is_primary":true}],"children":[]}}"#;

#[test]
fn a_file_that_does_not_parse_is_the_compiler_s_one_finding_and_no_failed_tool() {
    let fake = Fake::clean()
        .answering(
            "cargo fmt",
            Answer::Exits(1, String::new(), UNPARSED_FMT.to_owned()),
        )
        .answering(
            "cargo clippy",
            exits(101, &format!("{UNPARSED}\n{UNPARSED}")),
        )
        .answering("cargo doc", exits(101, UNPARSED));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[rustc] tools/xtask/src/stages/doc.rs:30: Unknown start of token: \\. — fix: Run `cargo clippy --workspace --all-targets` to read the whole message, and change the code as it says."
        ]
    );
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
    assert!(run.err.contains(
        &"note: `rustfmt` ran in 0.00 s, with 0 finding(s) and 0 failed tool(s).".to_owned()
    ));
}

/// What `cargo fmt --check` printed on standard error for a module that `cfg`
/// leaves out of this machine's build, `#[cfg(windows)] mod win;` in the
/// tool's binary, which does not parse; Clippy printed no message for it.
const UNBUILT_FMT: &str = "error: unknown start of token: \\\n --> /r/tools/xtask/src/win.rs:4:18\n  |\n4 | fn f() { let a = \\&1; }\n  |                  ^\n\nError writing files: failed to resolve mod `win`: cannot parse /r/tools/xtask/src/win.rs\n";
const UNBUILT: &str = "[rustfmt] tools/xtask/src/win.rs:4: The file does not parse: unknown start of token: \\. — fix: Correct the code at that line as the message says; `cargo fmt --all --check` prints the whole of it.";

#[test]
fn a_file_that_does_not_parse_and_that_no_build_here_compiles_is_rustfmt_s_one_finding() {
    let fake = Fake::clean().answering(
        "cargo fmt",
        Answer::Exits(1, String::new(), UNBUILT_FMT.to_owned()),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [UNBUILT]);
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
    assert!(run.err.contains(
        &"note: `rustfmt` ran in 0.00 s, with 1 finding(s) and 0 failed tool(s).".to_owned()
    ));
}

#[test]
fn two_files_that_do_not_parse_one_built_and_one_not_are_one_line_each() {
    let fake = Fake::clean()
        .answering(
            "cargo fmt",
            Answer::Exits(1, String::new(), format!("{UNPARSED_FMT}{UNBUILT_FMT}")),
        )
        .answering(
            "cargo clippy",
            exits(101, &format!("{UNPARSED}\n{UNPARSED}")),
        )
        .answering("cargo doc", exits(101, UNPARSED));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[rustc] tools/xtask/src/stages/doc.rs:30: Unknown start of token: \\. — fix: Run `cargo clippy --workspace --all-targets` to read the whole message, and change the code as it says.",
            UNBUILT,
        ]
    );
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

#[test]
fn a_formatter_that_fails_on_a_file_that_parses_is_still_its_failure() {
    let refused = "package `nonexistent` is not a member of the workspace\nThis utility formats all bin and lib files of the current crate using rustfmt.\n";
    let fake = Fake::clean().answering(
        "cargo fmt",
        Answer::Exits(1, String::new(), refused.to_owned()),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    let lines = tool_lines(&run.err);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with("tool `rustfmt` failed: `cargo fmt` ended with code 1"));
}

#[test]
fn a_finding_that_two_stages_report_is_printed_once_and_counted_once() {
    let fake = Fake::clean();
    let context = Context::load(&fake).expect("the fake answers cargo metadata");
    let stages: Vec<Box<dyn Stage>> = vec![Box::new(Planted("first")), Box::new(Planted("second"))];
    let (mut out, mut err) = (Vec::new(), Vec::new());

    let exit = xtask::verify(
        &stages,
        Scope::All,
        Format::Text,
        &context,
        &fake,
        &mut out,
        &mut err,
    );

    assert_eq!(exit, Exit::Findings);
    assert_eq!(String::from_utf8_lossy(&out).lines().count(), 1);
    let err = String::from_utf8_lossy(&err);
    assert!(err.contains("note: `first` ran in 0.00 s, with 1 finding(s) and 0 failed tool(s)."));
    assert!(err.contains("note: `second` ran in 0.00 s, with 0 finding(s) and 0 failed tool(s)."));
}
