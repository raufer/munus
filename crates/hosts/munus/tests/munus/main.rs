// SPDX-License-Identifier: Apache-2.0
//! The program as a reader meets it: each line's standard output, standard
//! error and exit class, in both forms, against the snapshots kept beside
//! this file, one file for each stream and one, `.exit`, for the exit class;
//! and what holds of the process for every line: its exit status, the
//! readable form, colour, a closed pipe and a hostile line's time. The
//! census, in `cli`'s tests, holds each leaf to the contract through the
//! outermost writer, and leaves these to the host.
//!
//! The program runs with no variable but those a case sets, so that the
//! caller's own `MUNUS_OUTPUT` or `NO_COLOR` never reaches it. Run with
//! `SNAPSHOTS=overwrite` to write the snapshots again, on purpose, as Cargo
//! writes its own.

use std::io::Read as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

/// A case: its name, the line after the program's name, and the variables it sets.
type Case = (
    &'static str,
    Vec<String>,
    &'static [(&'static str, &'static str)],
);

/// Returns each case.
fn cases() -> Vec<Case> {
    let words = |line: &[&str]| {
        line.iter()
            .map(|word| (*word).to_owned())
            .collect::<Vec<_>>()
    };
    let half = "a".repeat(100);
    vec![
        ("tree", words(&[]), &[]),
        ("leaf", words(&["describe", "--help"]), &[]),
        ("word", words(&["describe", "word", "grant"]), &[]),
        ("reason", words(&["describe", "unknown_name"]), &[]),
        ("code", words(&["describe", "code", "refused"]), &[]),
        ("unknown-name", words(&["describe", "refsued"]), &[]),
        ("unknown-command", words(&["descrbe", "grant"]), &[]),
        ("unknown-option", words(&["describe", "--humn"]), &[]),
        ("invalid-usage", words(&["describe", "word"]), &[]),
        ("invalid-value", words(&["describe", &half, &half]), &[]),
        (
            "invalid-setting",
            words(&["describe", "grant"]),
            &[("MUNUS_OUTPUT", "loud")],
        ),
        (
            "escape",
            words(&[
                "describe",
                "\u{1b}]0;title\u{7}\u{1b}[2J\u{202e}x\u{7f}\u{9b}",
            ]),
            &[],
        ),
        ("long-word", words(&["describe", &"a".repeat(HOSTILE)]), &[]),
    ]
}

/// The length of the hostile word, in bytes. What the tests hold is the
/// program's own bound, `cli::bound::ARGUMENT` (128 bytes), and this is far
/// above it. It stays under what Linux admits for one argument at `execve`,
/// 131,072 bytes with its closing NUL (`MAX_ARG_STRLEN`): a longer word is
/// refused by the system with `E2BIG` before the program starts, which would
/// test the system and not the program. macOS has no such limit for one
/// argument.
const HOSTILE: usize = 100_000;

/// Each form, by the name its snapshots carry, with the words that ask for it.
const FORMS: [(&str, &[&str]); 2] = [("json", &[]), ("human", &["--human"])];

/// Returns what the program printed and its exit class, for `words` under
/// `variables`; the test that calls it fails when the program cannot start.
fn munus(words: &[String], variables: &[(&str, &str)]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(words)
        .env_clear()
        .envs(variables.iter().copied())
        .output()
}

/// Returns `words` with `more` after them.
fn and(words: &[String], more: &[&str]) -> Vec<String> {
    words
        .iter()
        .cloned()
        .chain(more.iter().map(|word| (*word).to_owned()))
        .collect()
}

/// Returns the three files of `output`, each by the extension of its snapshot.
fn files(output: &Output) -> [(&'static str, Vec<u8>); 3] {
    let code = output.status.code();
    let class = code.map_or_else(|| "none\n".to_owned(), |code| format!("{code}\n"));
    [
        ("stdout", output.stdout.clone()),
        ("stderr", output.stderr.clone()),
        ("exit", class.into_bytes()),
    ]
}

#[test]
fn every_case_prints_what_its_snapshots_hold_in_both_forms() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/munus/snapshots");
    let overwrite = std::env::var("SNAPSHOTS").is_ok_and(|value| value == "overwrite");
    let mut differ = Vec::new();
    for (case, words, variables) in cases() {
        for (form, asks) in FORMS {
            for (file, printed) in files(&munus(&and(&words, asks), variables).unwrap()) {
                let path = folder.join(format!("{case}.{form}.{file}"));
                if overwrite {
                    std::fs::write(&path, &printed).unwrap();
                } else if std::fs::read(&path).ok().as_ref() != Some(&printed) {
                    differ.push(path.display().to_string());
                }
            }
        }
    }
    assert!(
        differ.is_empty(),
        "These snapshots differ from what the program prints: {differ:#?}. Read the change, then run with `SNAPSHOTS=overwrite` to write them again."
    );
}

#[test]
fn in_json_the_program_prints_its_one_line_and_exits_with_its_class() {
    for (case, words, variables) in cases() {
        let printed = munus(&words, variables).unwrap();
        let stdout = String::from_utf8(printed.stdout).unwrap();
        let line = stdout.strip_suffix('\n').unwrap();
        assert!(!line.contains('\n') && printed.stderr.is_empty(), "{case}");
        let output: wire::Output = serde_json::from_str(line).unwrap();
        assert_eq!(output.line().unwrap(), line, "{case}");
        let class = i32::from(output.exit_class().number());
        assert_eq!(printed.status.code(), Some(class), "{case}");
    }
}

#[test]
fn in_the_readable_form_a_result_goes_to_stdout_a_refusal_to_stderr_and_the_class_stays() {
    for (case, words, variables) in cases() {
        let json = munus(&words, variables).unwrap();
        let human = munus(&and(&words, &["--human"]), variables).unwrap();
        assert_eq!(human.status.code(), json.status.code(), "{case}");
        let refused = json.status.code() != Some(0);
        assert_eq!(
            (human.stdout.is_empty(), human.stderr.is_empty()),
            (refused, !refused),
            "{case}"
        );
    }
}

#[test]
fn the_variable_asks_for_the_readable_form_the_flag_wins_and_a_bad_value_is_refused_even_with_the_flag()
 {
    let grant = and(&[], &["describe", "grant"]);
    let flag = munus(&and(&grant, &["--human"]), &[]).unwrap();
    let variable = munus(&grant, &[("MUNUS_OUTPUT", "human")]).unwrap();
    assert_eq!(variable.stdout, flag.stdout);
    let both = munus(&and(&grant, &["--human"]), &[("MUNUS_OUTPUT", "json")]).unwrap();
    assert_eq!(both.stdout, flag.stdout);
    let refused = munus(&and(&grant, &["--human"]), &[("MUNUS_OUTPUT", "loud")]).unwrap();
    let rendered = String::from_utf8(refused.stderr).unwrap();
    assert_eq!(
        (refused.status.code(), refused.stdout.is_empty()),
        (Some(2), true)
    );
    assert!(
        rendered.contains("reason: invalid_setting") && rendered.contains("next: none"),
        "{rendered}"
    );
}

#[test]
fn no_code_of_the_terminal_is_written_to_a_pipe_or_under_no_color_whatever_the_caller_gave() {
    let escape = and(
        &[],
        &["describe", "\u{1b}]0;title\u{7}\u{1b}[2J", "--human"],
    );
    for variables in [&[][..], &[("NO_COLOR", "1")][..]] {
        for words in [
            and(&[], &["describe", "--human"]),
            and(&[], &["clam", "--human"]),
            escape.clone(),
        ] {
            let printed = munus(&words, variables).unwrap();
            let raw = |bytes: &[u8]| {
                bytes
                    .iter()
                    .any(|byte| (*byte < 0x20 && *byte != b'\n') || *byte == 0x7f)
            };
            assert!(!raw(&printed.stdout) && !raw(&printed.stderr), "{words:?}");
        }
    }
}

#[test]
fn the_line_holds_no_character_at_which_a_reader_of_lines_would_end_a_line() {
    let name = "a\u{85}b\u{2028}c\u{9b}d\u{7f}e\u{2029}f";
    let printed = munus(&and(&[], &["describe", name]), &[]).unwrap();
    let stdout = String::from_utf8(printed.stdout).unwrap();
    let enders = [
        '\u{85}', '\u{2028}', '\u{2029}', '\u{9b}', '\u{7f}', '\r', '\u{b}', '\u{c}', '\u{1c}',
        '\u{1d}', '\u{1e}',
    ];
    assert!(!stdout.contains(enders), "{stdout:?}");
    assert_eq!(
        (stdout.matches('\n').count(), stdout.ends_with('\n')),
        (1, true)
    );
    let output: wire::Output = serde_json::from_str(stdout.trim_end()).unwrap();
    assert_eq!(output.line().unwrap(), stdout.trim_end());
    let rendered = munus(&and(&[], &["describe", name, "--human"]), &[]).unwrap();
    let rendered = String::from_utf8(rendered.stderr).unwrap();
    assert!(!rendered.contains(enders), "{rendered:?}");
    assert_eq!(rendered.matches('\n').count(), rendered.lines().count());
}

#[test]
fn help_prints_the_same_bytes_as_describe() {
    let line = |words: &[&str]| munus(&and(&[], words), &[]).unwrap().stdout;
    assert_eq!(line(&["--help"]), line(&["describe"]));
    assert_eq!(line(&[]), line(&["describe"]));
    assert_eq!(
        line(&["describe", "--help"]),
        line(&["describe", "describe"])
    );
}

#[test]
fn a_closed_pipe_on_a_success_exits_one_with_a_note() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_munus"))
        .arg("describe")
        .env_clear()
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let status = child.wait().unwrap();
    let mut note = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut note)
        .unwrap();
    assert_eq!(status.code(), Some(1));
    assert_eq!(
        note,
        "note: `munus` stopped on a fault of its own: a stream could not be written.\n"
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "this test measures how long a hostile line takes on the system's clock"
)]
fn a_hostile_line_and_the_widest_the_bounds_admit_are_answered_in_well_under_a_second_and_bounded()
{
    let wide = "w".repeat(cli::bound::ARGUMENT);
    let widest: Vec<String> = vec![wide.clone(); cli::bound::WORDS];
    let mut under_describe = and(&[], &["describe"]);
    under_describe.extend(vec![wide; cli::bound::WORDS - 1]);
    // The system's first start of a freshly built program is not the line's work: start it once, untimed.
    munus(&and(&[], &["describe"]), &[]).unwrap();
    for words in [
        and(&[], &["describe", &"a".repeat(HOSTILE)]),
        and(&[], &[&"b".repeat(HOSTILE)]),
        and(&[], &["describe", "--x", &"c".repeat(120)]),
        vec!["zz".to_owned(); 40_000],
        and(&["describe".to_owned()], &vec!["zz"; 60_000]),
        widest,
        under_describe,
    ] {
        let started = std::time::Instant::now();
        let printed = munus(&words, &[]).unwrap();
        let took = started.elapsed();
        assert!(took.as_millis() < 500, "{took:?}");
        assert!(
            printed.stdout.len() <= cli::bound::REFUSAL + 1,
            "{}",
            printed.stdout.len()
        );
    }
}
