// SPDX-License-Identifier: Apache-2.0
//! The two faults that no line of a leaf provokes, held once, here: a fault
//! of the program, which prints `internal_error`, and a write that fails;
//! and the census's own reading of a line.

use std::io::Write;

use munus_cli::{Colour, Ran, Settings, Streams, SystemClock, Tree};
use serde_json::{Map, Value, json};

use crate::census::words_of;
use crate::planted::{Failed, planted, with};

/// Meets a fault of the program.
fn faulty(_: &Tree, _: Map<String, Value>) -> Ran {
    Err(munus_cli::Error::Json)
}

/// Returns what the outermost writer gives for `words` on `tree`: its status, standard output and standard error.
fn written(tree: Result<&Tree, munus_cli::Error>, words: &[&str]) -> (u8, String, String) {
    let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut streams = Streams::new((&mut out, Colour::Off), (&mut err, Colour::Off));
    let status = munus_cli::run(
        tree,
        &words,
        &Settings::default(),
        &SystemClock,
        &mut streams,
    );
    (
        status,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

/// A fault of the program prints `internal_error` and exits 1.
///
/// Scenario: the outermost writer, `cli::run`, given two lines: `faulty qqq`, on the program's
/// tree with one more leaf, `faulty`, whose run meets a fault, a value that did not become
/// JSON; and `describe`, where the tree itself could not be made.
///
/// Expected behavior:
/// - `faulty qqq` exits 1 and prints one line on standard output;
/// - that line's command is `faulty`, its reason `internal_error` and its `args` the name
///   `qqq`;
/// - its first next action is the literal retry, `munus faulty qqq`;
/// - standard error is asserted whole: the one note that `munus` stopped on a fault of its
///   own, a value that did not become JSON or JSON that did not become a value;
/// - `describe` with no tree exits 1, with the command `munus` and no `args`.
#[test]
fn a_fault_of_the_program_prints_internal_error_and_exits_one() -> Result<(), Failed> {
    let tree = with(planted("faulty", faulty)?)?;
    let (status, out, err) = written(Ok(&tree), &["faulty", "qqq"]);
    let line: Value = serde_json::from_str(out.trim_end())?;
    assert_eq!((status, out.matches('\n').count()), (1, 1));
    assert_eq!(
        (&line["command"], &line["error"]["reason"], &line["args"]),
        (
            &json!("faulty"),
            &json!("internal_error"),
            &json!({ "name": "qqq" })
        )
    );
    assert_eq!(line["next_actions"][0]["command"], "munus faulty qqq");
    assert_eq!(
        err,
        "note: `munus` stopped on a fault of its own: a value did not become JSON, or the JSON did not become a value.\n"
    );
    let (status, out, _) = written(Err(munus_cli::Error::Thread), &["describe"]);
    let line: Value = serde_json::from_str(out.trim_end())?;
    assert_eq!(
        (status, &line["command"], line.get("args")),
        (1, &json!("munus"), None)
    );
    Ok(())
}

/// A stream whose reader is gone, as a closed pipe is.
struct Closed;

impl Write for Closed {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }
}

/// A write that fails exits 1, with a note.
///
/// Scenario: the program's tree and the line `describe`, run by the outermost writer,
/// `cli::run`, whose standard output is a stream whose reader is gone, as a closed pipe's
/// is.
///
/// Expected behavior:
/// - it exits 1, and standard error is asserted whole: the one note that `munus` stopped on a
///   fault of its own, a stream that could not be written.
#[test]
fn a_write_that_fails_exits_one_with_a_note() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let (mut closed, mut err) = (Closed, Vec::new());
    let mut streams = Streams::new((&mut closed, Colour::Off), (&mut err, Colour::Off));
    let status = munus_cli::run(
        Ok(&tree),
        &["describe".to_owned()],
        &Settings::default(),
        &SystemClock,
        &mut streams,
    );
    assert_eq!(
        (status, String::from_utf8(err)?),
        (
            1,
            "note: `munus` stopped on a fault of its own: a stream could not be written.\n"
                .to_owned()
        )
    );
    Ok(())
}

/// The census splits a line into words as a shell splits it.
///
/// Scenario: five literal commands: `munus describe 'legal hold'`, a quoted word with a
/// space; `munus describe 'it'\''s'`, a quote escaped between two quoted parts; `munus`
/// alone; `other describe`, of another program; and `munus 'open`, a quote left open.
///
/// Expected behavior:
/// - the first is the words `describe` and `legal hold`;
/// - the second is the words `describe` and `it's`;
/// - `munus` alone is no words;
/// - `other describe` is not read;
/// - `munus 'open` is not read.
#[test]
fn a_line_is_split_as_a_shell_splits_it() {
    let words = |words: &[&str]| Some(words.iter().map(|word| (*word).to_owned()).collect());
    assert_eq!(
        words_of("munus describe 'legal hold'"),
        words(&["describe", "legal hold"])
    );
    assert_eq!(
        words_of(r"munus describe 'it'\''s'"),
        words(&["describe", "it's"])
    );
    assert_eq!(words_of("munus"), Some(Vec::new()));
    assert_eq!(words_of("other describe"), None);
    assert_eq!(words_of("munus 'open"), None);
}
