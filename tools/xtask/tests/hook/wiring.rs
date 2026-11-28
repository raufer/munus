// SPDX-License-Identifier: Apache-2.0
//! The settings that wire the hooks, `.claude/settings.json`, held whole to
//! what the tool's own table gives, and the table held to what Claude Code
//! names. No stage reads the file: a change to it is a change to a file
//! this binary reads, so that these tests run. The lines themselves are
//! run by `.github/hook-lines.sh`, since no test starts a program.

use serde_json::{Value, json};
use xtask::args::hook::host::{CLAUDE, Event, Host, STOP_TIMEOUT};
use xtask::args::hook::stop::LIMIT;

/// The repository's settings of Claude Code, as committed.
const SETTINGS: &str = include_str!("../../../../.claude/settings.json");

/// The settings hold the one variable and the hooks that the tool's table
/// gives, and nothing else.
///
/// Scenario: `.claude/settings.json` as committed, and the `hooks` object
/// that the tool makes of its table for Claude Code.
///
/// Expected behavior:
/// - the file is, value for value, an `env` that sets
///   `CLAUDE_CODE_DISABLE_SHIP` to the text `1` and that `hooks` object: a
///   hook added, dropped or aimed elsewhere, a matcher or a timeout moved,
///   or a key beside the two, is a difference.
#[test]
fn the_settings_hold_the_one_variable_and_the_hooks_of_the_tool_s_table_and_nothing_else() {
    let settings: Value = serde_json::from_str(SETTINGS).unwrap_or_default();

    assert_eq!(
        settings,
        json!({
            "env": {"CLAUDE_CODE_DISABLE_SHIP": "1"},
            "hooks": Host::Claude.settings(),
        })
    );
}

/// Each event is wired under Claude Code's own name for it, to one line that
/// runs the built tool and passes where there is none.
///
/// Scenario: the table of what Claude Code wires, and the line of the
/// settings for each of the three events.
///
/// Expected behavior:
/// - the start is `SessionStart`, matched on its four sources, given 10
///   seconds; the guard is `PreToolUse`, matched on `Bash`, given 10; the
///   stop is `Stop`, with no matcher, given 120;
/// - the stop's seconds are more than the tool's own limit;
/// - each line finds the tool under `CARGO_TARGET_DIR`, or else under
///   `target` of the folder the session started in, runs it with the
///   event's word and `--host claude`, and exits 0 where there is none;
/// - only the start's line speaks where there is none, and says that the
///   hooks are off and how to build the tool.
#[test]
fn each_event_is_wired_under_claude_code_s_name_to_one_line_that_runs_the_built_tool() {
    assert_eq!(
        CLAUDE.map(|wired| (wired.event, wired.name, wired.matcher, wired.timeout)),
        [
            (
                Event::Start,
                "SessionStart",
                Some("startup|resume|clear|compact"),
                10
            ),
            (Event::Shell, "PreToolUse", Some("Bash"), 10),
            (Event::Stop, "Stop", None, 120),
        ]
    );
    assert!(STOP_TIMEOUT > LIMIT.as_secs());
    assert_eq!(
        Host::Claude.line(Event::Shell),
        "x=\"${CARGO_TARGET_DIR:-$CLAUDE_PROJECT_DIR/target}/debug/xtask\"; [ -x \"$x\" ] || exit 0; exec \"$x\" hook shell --host claude"
    );
    assert_eq!(
        Host::Claude.line(Event::Stop),
        "x=\"${CARGO_TARGET_DIR:-$CLAUDE_PROJECT_DIR/target}/debug/xtask\"; [ -x \"$x\" ] || exit 0; exec \"$x\" hook stop --host claude"
    );
    assert_eq!(
        Host::Claude.line(Event::Start),
        "x=\"${CARGO_TARGET_DIR:-$CLAUDE_PROJECT_DIR/target}/debug/xtask\"; [ -x \"$x\" ] || { echo \"munus: the hooks of this checkout are off: no built tool is at $x. Run cargo xtask here to build it. A build folder that is set for one command, or in the configuration of cargo, is not seen.\"; exit 0; }; exec \"$x\" hook start --host claude"
    );
}
