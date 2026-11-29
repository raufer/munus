// SPDX-License-Identifier: Apache-2.0
//! What holds of every event: the command exits 0 whatever happens, a tool
//! built from another workspace says nothing, and words that cannot be
//! read are a line for the person.

use std::io::{self, Write};

use xtask::finding::Exit;

use crate::{Machine, Turn, hook, root, stopping, told, typed};

/// A writer that takes nothing, as a closed standard output.
struct Closed;

impl Write for Closed {
    fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(io::ErrorKind::BrokenPipe))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A tool built from another workspace says nothing, and starts nothing.
///
/// Scenario: sessions asked every event, with a forced push for the guard
/// and a stop that would run the lints: one started in a folder that is not
/// the workspace the tool was built from, and one whose host gives no
/// folder; then one started in the workspace under a spelling that ends
/// with `/`.
///
/// Expected behavior:
/// - in the first two, each event prints nothing, and no program starts;
/// - in the third, which is the workspace, the guard refuses.
#[test]
fn a_tool_built_from_another_workspace_says_nothing_and_starts_nothing() {
    let forced = typed("git push --force");
    let events = [
        ("start", String::new()),
        ("shell", forced.clone()),
        ("stop", stopping(Turn::First)),
    ];
    for (event, payload) in &events {
        let branch = || Machine::on_branch("M\0crates/wire/src/lib.rs\0").given(payload);
        let elsewhere = branch().with_var("CLAUDE_PROJECT_DIR", "/elsewhere/munus");
        let nowhere = branch().nowhere();
        for machine in [elsewhere, nowhere] {
            assert_eq!(hook(event, &machine), Vec::<String>::new(), "{event}");
            assert_eq!(machine.started(), Vec::<String>::new(), "{event}");
        }
    }
    let spelled = Machine::on_branch("M\0crates/wire/src/lib.rs\0")
        .with_var("CLAUDE_PROJECT_DIR", &format!("{}/", root()))
        .given(&forced);

    assert_eq!(hook("shell", &spelled).len(), 1);
}

/// Each git that the start and the guard start is started to ask alone,
/// and they start no other program.
///
/// Scenario: a session's start on a branch with one changed file; and a
/// push that names no branch, typed while `main` is checked out, for which
/// the guard asks git the branch and the remote's address.
///
/// Expected behavior:
/// - the start starts git, and nothing else;
/// - so does the guard, which asks twice;
/// - each of those starts has git's optional locks off.
#[test]
fn each_git_that_the_start_and_the_guard_start_only_asks_and_they_start_no_other_program() {
    let start = Machine::on_branch("M\0crates/wire/src/lib.rs\0");
    let guard = Machine::on_branch("")
        .answering("git symbolic-ref", crate::fake::exits(0, "main\n"))
        .given(&typed("git push"));

    hook("start", &start);
    hook("shell", &guard);

    for (machine, asked) in [(&start, 6), (&guard, 2)] {
        let started = machine.started();
        assert_eq!(started.len(), asked, "{started:?}");
        assert!(started.iter().all(|line| line.starts_with("git ")));
        assert_eq!(
            machine.fake.found("git ", "GIT_OPTIONAL_LOCKS"),
            vec![Some("0".to_owned()); asked]
        );
    }
}

/// Words that the command cannot read are a line for the person, and the
/// command still exits 0.
///
/// Scenario: the command lines `hook halt --host claude`, `hook stop --host
/// other`, `hook stop` and `hook stop --host claude --fast`, as a mistyped
/// line of the settings would give them, each with a stop's payload.
///
/// Expected behavior:
/// - each exits 0, and prints one line for the person that says the hook's
///   line could not be read, why, and how to read its usage;
/// - no program starts.
#[test]
fn words_that_the_command_cannot_read_are_a_line_for_the_person_and_exit_0() {
    let cases = [
        (
            "hook halt --host claude",
            "`hook` is given no event it answers: `halt`.",
        ),
        (
            "hook stop --host other",
            "`hook` is given no host it knows: `other`.",
        ),
        ("hook stop", "`hook` is given no host it knows: none."),
        (
            "hook stop --host claude --fast",
            "`hook` takes no argument `--fast`.",
        ),
    ];
    for (line, why) in cases {
        let machine =
            Machine::on_branch("M\0crates/wire/src/lib.rs\0").given(&stopping(Turn::First));
        let args: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());

        let exit = xtask::run(&args, &machine, &mut out, &mut err);

        assert_eq!(exit, Exit::Clean, "{line}");
        assert_eq!(
            String::from_utf8_lossy(&out).trim_end(),
            told(&format!(
                "munus: a hook's line could not be read, so the hook did nothing. {why} Run `cargo xtask` to read its usage."
            )),
            "{line}"
        );
        assert_eq!(machine.started(), Vec::<String>::new(), "{line}");
    }
}

/// A reply that cannot be written, and a payload that cannot be read, still
/// exit 0.
///
/// Scenario: a forced push's payload answered into a standard output that
/// takes nothing; and the guard and the stop each given a payload that is
/// no JSON, and the guard one that holds no command.
///
/// Expected behavior:
/// - the first exits 0, though its refusal was not written;
/// - each of the others exits 0 and prints one line for the person, which
///   names the hook and says why the payload could not be read;
/// - no program starts for a payload that cannot be read.
#[test]
fn a_reply_that_cannot_be_written_and_a_payload_that_cannot_be_read_still_exit_0() {
    let machine = Machine::on_branch("").given(&typed("git push --force"));
    let args = ["hook", "shell", "--host", "claude"].map(str::to_owned);

    let exit = xtask::run(&args, &machine, &mut Closed, &mut Vec::new());

    assert_eq!(exit, Exit::Clean);
    let unread = Machine::on_branch("M\0crates/wire/src/lib.rs\0").given("not json");
    assert_eq!(
        hook("stop", &unread),
        [told(
            "munus: the hook `stop` could not read its payload (it is no JSON: expected ident at line 1 column 2), so it did nothing."
        )]
    );
    assert_eq!(
        hook("shell", &unread),
        [told(
            "munus: the hook `shell` could not read its payload (it is no JSON: expected ident at line 1 column 2), so it did nothing."
        )]
    );
    let empty = Machine::on_branch("").given("{}");
    assert_eq!(
        hook("shell", &empty),
        [told(
            "munus: the hook `shell` could not read its payload (it holds no `tool_input.command`), so it did nothing."
        )]
    );
    assert_eq!(unread.started(), Vec::<String>::new());
}
