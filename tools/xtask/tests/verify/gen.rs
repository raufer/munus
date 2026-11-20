// SPDX-License-Identifier: Apache-2.0
//! The generated files: `cargo xtask gen`, `gen --check`, and the stage `gen`
//! of `verify`, which finds a stale file (`[gen]`) and a change that an older
//! client could not read (`OUT-003`), a committed schema rewritten by hand
//! among them. Each case under `cases/gen/` was recorded on a scratch git
//! repository, as `known.rs` reads them; the rest run on the fake machine.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, heads, run, tool_lines};
use crate::known::{NONE, recorded, replayed};

/// The generator's run with `--check`, as the stage starts it.
const CHECK: &str =
    "cargo run --quiet --message-format json -p munus-wire --example schemas -- --check";

/// The command tree's generator's run with `--check`, as the stage starts it.
const WORDS: &str =
    "cargo run --quiet --message-format json -p munus-cli --example words -- --check";

/// The start of the generator's run with `--base`.
const BASE: &str = "--example schemas -- --base";

/// The note of the stage `gen`.
fn note(err: &[String]) -> Option<&str> {
    err.iter()
        .map(String::as_str)
        .find(|line| line.starts_with("note: `gen` "))
}

#[test]
fn a_schema_rewritten_by_hand_after_a_field_is_removed_is_out_003_against_the_base() {
    assert_eq!(
        replayed(include_str!("cases/gen/by-hand.txt")),
        [
            "[OUT-003] crates/wire/schemas/description.v1.json:1",
            "[OUT-003] crates/wire/schemas/description.v1.json:1",
        ]
    );
}

#[test]
fn the_finding_names_the_file_the_break_and_the_base_and_restores_the_file() {
    let (fake, args, printed) = recorded(include_str!("cases/gen/by-hand.txt"));

    let run = run(&args, &fake);

    let first = run.out.first().map_or_default(String::as_str);
    assert!(first.contains("The file breaks a client written against its copy at `main`, from `"));
    assert!(first.contains("the shape#`word`.word: the field `section` is removed."));
    assert!(first.contains(" — fix: Restore the file with `git checkout "));
    assert!(first.contains(" -- crates/wire/schemas/description.v1.json`"));
    assert_eq!(run.out, printed);
    assert!(fake.ran(CHECK) && fake.ran(BASE));
}

#[test]
fn a_reason_taken_out_of_the_registry_by_hand_is_out_003_by_the_registry_s_rule() {
    let (fake, args, _) = recorded(include_str!("cases/gen/registry-by-hand.txt"));
    let run = run(&args, &fake);

    assert_eq!(
        heads(&run.out),
        [
            "[OUT-003] crates/wire/registry.v1.json:1",
            "[gen] crates/wire/registry.v1.json:1",
        ]
    );
    assert!(run.out[0].contains("the reason \"timed_out\" leaves the registry."));
}

#[test]
fn the_notice_reworded_in_a_copy_or_in_its_one_source_leaves_a_copy_stale() {
    assert_eq!(
        replayed(include_str!("cases/gen/notice-reworded.txt")),
        ["[gen] README.md:1"]
    );
    assert_eq!(
        replayed(include_str!("cases/gen/notice-source-reworded.txt")),
        [
            "[gen] README.md:1",
            "[gen] models/reference/README.md:1",
            "[gen] site/docusaurus.config.js:1"
        ]
    );
}

#[test]
fn a_generated_file_deleted_is_stale_and_a_break_against_the_base() {
    let (fake, args, _) = recorded(include_str!("cases/gen/removed.txt"));
    let run = run(&args, &fake);

    assert_eq!(
        heads(&run.out),
        [
            "[GUIDE-001] crates/wire/AGENTS.md:60",
            "[OUT-003] crates/wire/registry.v1.json:1",
            "[gen] crates/wire/registry.v1.json:1",
            "[rustc] crates/wire/tests/wire/schemas.rs:26",
        ]
    );
    assert!(run.out[1].contains("the file is removed"));
}

#[test]
fn a_field_removed_and_its_schema_left_as_it_was_is_out_003_against_the_sources() {
    let (fake, args, _) = recorded(include_str!("cases/gen/unregenerated.txt"));
    let run = run(&args, &fake);

    assert_eq!(
        heads(&run.out),
        [
            "[OUT-003] crates/wire/schemas/description.v1.json:1",
            "[OUT-003] crates/wire/schemas/description.v1.json:1",
        ]
    );
    assert!(run.out.iter().all(|line| line.contains(
        "The sources now give a file that breaks a client written against the committed one:"
    )));
    assert!(!fake.ran(BASE));
}

#[test]
fn a_change_of_words_left_ungenerated_is_a_stale_file() {
    assert_eq!(
        replayed(include_str!("cases/gen/stale.txt")),
        ["[gen] crates/wire/schemas/description.v1.json:1"]
    );
}

#[test]
fn a_change_of_words_generated_and_committed_passes_against_the_base() {
    let (fake, args, _) = recorded(include_str!("cases/gen/reworded.txt"));

    let run = run(&args, &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert!(fake.ran(BASE));
    assert!(note(&run.err).is_some_and(|line| line.contains(
        "the change touches `crates/wire/schemas/description.v1.json`, each judged against its copy at `main`"
    )));
}

#[test]
fn in_a_repository_with_no_commit_nothing_is_held_against_a_base_and_the_note_says_so() {
    let (fake, args, _) = recorded(include_str!("cases/gen/no-commit.txt"));

    let run = run(&args, &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert!(fake.ran(CHECK) && !fake.ran(BASE));
    // A repository with no commit has none to ask git for: a real git
    // refuses `ls-tree` or `show` of one, which would be a failed tool.
    assert_eq!(fake.lines("no commit"), Vec::<String>::new());
    assert!(note(&run.err).is_some_and(|line| line.ends_with(
        "The repository holds no commit, so no generated file was held against a base."
    )));
}

#[test]
fn on_a_base_of_head_the_uncommitted_change_is_held_and_the_note_says_so() {
    let (fake, args, _) = recorded(include_str!("cases/gen/base-head.txt"));

    let run = run(&args, &fake);

    assert_eq!(
        heads(&run.out),
        [
            "[OUT-003] crates/wire/registry.v1.json:1",
            "[gen] crates/wire/registry.v1.json:1",
        ]
    );
    assert!(run.out[0].contains("its copy at `HEAD`"));
    assert!(note(&run.err).is_some_and(|line| {
        line.ends_with("The base is `HEAD`, so only the uncommitted change is held.")
    }));
}

#[test]
fn a_base_that_git_cannot_read_is_git_s_failure_naming_what_was_not_held() {
    let (fake, args, printed) = recorded(include_str!("cases/gen/unreadable.txt"));

    let run = run(&args, &fake);

    assert_eq!((run.exit, run.out.clone()), (Exit::ToolFailed, printed));
    let failed = tool_lines(&run.err);
    assert!(
        failed
            .iter()
            .any(|line| line.starts_with("tool `git` failed: ")
                && line.contains(
                    "So `crates/wire/schemas/description.v1.json` was not held against the base."
                )),
        "{failed:?}"
    );
    assert!(!fake.ran(BASE));
}

#[test]
fn outside_a_git_repository_each_generator_is_checked_and_none_is_held_against_a_base() {
    let fake = Fake::clean();

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert_eq!((fake.lines(CHECK).len(), fake.lines(WORDS).len()), (1, 1));
    assert!(!fake.ran(BASE));
    assert_eq!(
        note(&run.err).map(|line| line.split_once(" s, ").map(|(_, rest)| rest.to_owned())),
        Some(Some("with 0 finding(s) and 0 failed tool(s). It ran `munus-wire`, `munus-cli`, `replay`, `xtask hubs`, `xtask copies` with `--check`. The changed set is unknown, so no generated file was held against a base.".to_owned()))
    );
}

#[test]
fn a_change_to_none_of_a_generator_s_paths_does_not_run_it() {
    let fake = Fake::clean().in_git("M\0models/reference/kernel/admit.py\0", "");

    let run = run("verify --fast", &fake);

    assert!(!fake.ran("--example"));
    assert_eq!(
        note(&run.err),
        Some(
            "note: `gen` did not run. The change touches no generator's sources or files and not the workspace's build."
        )
    );
}

#[test]
fn a_change_to_the_workspace_s_build_or_a_source_checks_the_generator_and_holds_nothing() {
    for path in ["Cargo.lock", "crates/wire/src/describe.rs"] {
        let fake = Fake::clean().in_git(&format!("M\0{path}\0"), "");

        let run = run("verify --fast", &fake);

        assert_eq!(fake.lines(CHECK).len(), 1, "{path}");
        assert!(!fake.ran(BASE), "{path}");
        assert!(
            note(&run.err).is_some_and(|line| line
                .ends_with("The change rewrites no file that a generator holds against its base.")),
            "{path}"
        );
    }
}

#[test]
fn a_generator_that_does_not_build_is_the_compiler_s_finding_and_no_failed_tool() {
    let message = r#"{"reason":"compiler-message","message":{"level":"error","code":{"code":"E0425"},"message":"cannot find value `x` in this scope","spans":[{"file_name":"crates/wire/src/describe.rs","line_start":9,"is_primary":true}],"children":[],"rendered":"error[E0425]"}}"#;
    let fake = Fake::clean()
        .in_git("M\0crates/wire/src/describe.rs\0", "")
        .answering(CHECK, exits(101, &format!("{message}\n")));

    let run = run("verify --fast", &fake);

    assert_eq!(heads(&run.out), ["[E0425] crates/wire/src/describe.rs:9"]);
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

/// What cargo printed when the generator of `munus-wire` was run and cargo's
/// own lint, denied in the workspace, stopped its build: a build script with
/// a dependency it does not use.
const STOPPED: &str = "error: unused dependency `memchr`
  --> crates/wire/Cargo.toml:28:1
   |
28 | memchr = \"2.8.3\"
   | ^^^^^^^^^^^^^^^^
   |
   = note: `cargo::unused_dependencies` is set to `deny` in `[lints]`
help: consider removing the dependency on `memchr`
error: could not finalize `munus-wire` (manifest) due to 1 previous error
";

#[test]
fn a_generator_whose_build_a_denied_cargo_lint_stops_is_the_lint_s_finding_and_no_failed_tool() {
    let fake = Fake::clean()
        .in_git("M\0crates/wire/src/describe.rs\0", "")
        .answering(CHECK, Answer::Exits(101, String::new(), STOPPED.to_owned()));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[cargo::unused_dependencies] crates/wire/Cargo.toml:28: Unused dependency `memchr`. — fix: Consider removing the dependency on `memchr`."
        ]
    );
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

#[test]
fn a_generator_that_fails_without_a_line_is_its_failed_tool() {
    let fake = Fake::clean().answering(
        CHECK,
        Answer::Exits(2, String::new(), "error: the copy is not JSON\n".to_owned()),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `munus-wire` failed: `cargo run` ended with code 2 and reported no finding. It printed: error: the copy is not JSON. — fix: Run `cargo run --quiet --message-format json -p munus-wire --example schemas -- --check` alone to read the whole of its output, and correct what stops it."
        ]
    );
}

#[test]
fn gen_writes_and_names_each_file_it_wrote() {
    let (fake, args, _) = recorded(include_str!("cases/gen/gen-writes.txt"));

    let run = run(&args, &fake);

    assert_eq!((run.exit, run.out.clone()), (Exit::Clean, Vec::new()));
    assert!(run.err.iter().any(|line| line.starts_with("note: `munus-wire` ran in ")
        && line.ends_with(
            "with 0 finding(s) and 0 failed tool(s). It wrote `crates/wire/schemas/description.v1.json`."
        )));
}

#[test]
fn gen_on_a_fresh_tree_writes_nothing_and_says_so() {
    let (fake, args, _) = recorded(include_str!("cases/gen/gen-fresh.txt"));

    let run = run(&args, &fake);

    assert_eq!((run.exit, run.out.clone()), (Exit::Clean, Vec::new()));
    for generator in [
        "munus-wire",
        "munus-cli",
        "replay",
        "xtask hubs",
        "xtask copies",
    ] {
        assert!(
            run.err.iter().any(
                |line| line.starts_with(&format!("note: `{generator}` ran in "))
                    && line.ends_with(
                        "It wrote nothing: every file it generates was already what it writes."
                    )
            ),
            "{generator}: {:?}",
            run.err
        );
    }
    assert!(
        run.err
            .iter()
            .any(|line| line.starts_with("note: `gen` ran 5 generator(s) in "))
    );
}

#[test]
fn a_change_to_the_specification_s_words_left_ungenerated_is_a_stale_table() {
    let (fake, args, _) = recorded(include_str!("cases/gen/words-stale.txt"));

    let run = run(&args, &fake);

    assert_eq!(
        run.out,
        [
            "[gen] crates/cli/cli/src/words.rs:1: The file is not what the generator `munus-cli` writes from the sources as they stand. — fix: Run `cargo xtask gen`, and commit what it writes."
        ]
    );
    assert!(fake.ran(WORDS) && !fake.ran(CHECK) && !fake.ran(BASE));
}

#[test]
fn gen_check_names_a_stale_table_of_words() {
    let (fake, args, _) = recorded(include_str!("cases/gen/words-check-stale.txt"));

    let run = run(&args, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(heads(&run.out), ["[gen] crates/cli/cli/src/words.rs:1"]);
    assert!(fake.ran(CHECK) && fake.ran(WORDS));
}

#[test]
fn gen_writes_the_table_of_words_and_names_it() {
    let (fake, args, _) = recorded(include_str!("cases/gen/words-gen-writes.txt"));

    let run = run(&args, &fake);

    assert_eq!((run.exit, run.out.clone()), (Exit::Clean, Vec::new()));
    assert!(
        run.err
            .iter()
            .any(|line| line.starts_with("note: `munus-cli` ran in ")
                && line.ends_with("It wrote `crates/cli/cli/src/words.rs`."))
    );
}

#[test]
fn a_change_to_the_specification_alone_checks_the_words_and_not_the_wire() {
    let fake = Fake::clean().in_git("M\0docs/spec/kernel.md\0", "");

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.err);
    assert_eq!(fake.lines(WORDS).len(), 1);
    assert!(!fake.ran(CHECK) && !fake.ran(BASE));
    assert!(note(&run.err).is_some_and(|line| line.contains("It ran `munus-cli` with `--check`.")));
}

#[test]
fn gen_refuses_a_change_an_older_client_could_not_read_and_writes_nothing() {
    let (fake, args, _) = recorded(include_str!("cases/gen/gen-refuses.txt"));

    let run = run(&args, &fake);

    assert_eq!(run.exit, Exit::Findings);
    // The command tree calls `Word::new` with the section that the change
    // takes out, so its generator does not build: the compiler's finding,
    // and no failed tool.
    assert_eq!(
        heads(&run.out),
        [
            "[E0061] crates/cli/cli/src/describe/lookup.rs:149",
            "[OUT-003] crates/wire/schemas/description.v1.json:1",
            "[OUT-003] crates/wire/schemas/description.v1.json:1",
        ]
    );
    assert!(
        run.err
            .iter()
            .any(|line| line.starts_with("note: `munus-wire` ")
                && line.ends_with("with 2 finding(s) and 0 failed tool(s). It wrote nothing."))
    );
    assert!(
        run.err
            .iter()
            .any(|line| line.starts_with("note: `munus-cli` ")
                && line.ends_with("with 1 finding(s) and 0 failed tool(s). It wrote nothing."))
    );
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

#[test]
fn gen_check_finds_a_stale_file_and_names_the_command_that_mends_it() {
    let (fake, args, _) = recorded(include_str!("cases/gen/check-stale.txt"));

    let run = run(&args, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[gen] crates/wire/schemas/description.v1.json:1: The file is not what the generator `munus-wire` writes from the sources as they stand. — fix: Run `cargo xtask gen`, and commit what it writes."
        ]
    );
    assert!(fake.ran(CHECK));
}

#[test]
fn gen_check_on_a_fresh_tree_is_clean() {
    assert_eq!(replayed(include_str!("cases/gen/check-fresh.txt")), NONE);
}
