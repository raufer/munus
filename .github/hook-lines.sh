#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Runs each line of `.claude/settings.json` that runs a hook, as a session's
# host runs it: a shell line, with the event's payload on standard input and
# the folder the session started in in `CLAUDE_PROJECT_DIR`.
#
#   with no built tool   each line exits 0 and prints nothing, in a folder
#                        that holds no `target`; and so it does where
#                        `CARGO_TARGET_DIR` names a folder that holds a
#                        program in the tool's place, since a line reads the
#                        checkout's own `target` and no other build folder
#   where the null       each line exits 0 and prints nothing, run with that
#   device cannot be     device's path replaced by one that no folder holds:
#   opened               its redirection stands on a group, which a shell
#                        passes over, where a failed `exec` would end it
#   with a tool that     each line exits 0 and prints nothing, over a program
#   fails                in the tool's place that prints words and exits 2,
#                        as a tool built before it had `hook` does: a line
#                        answers only where the tool answered
#   with the tool        the guard refuses a forced push and passes a plain
#                        command; a stop that a hook already continued says
#                        nothing; a payload that is no JSON is a line for
#                        the person; every line exits 0
#
# Every line, in every case but that of the null device, writes nothing on
# standard error; there the shell itself says that it could not open it.
#
# No test of the tool may start a program, so this script is what runs the
# lines; the tests of `tools/xtask/tests/hook/` hold their text. It starts no
# session of an agent. It needs `jq`, and for its second half the tool built
# in this checkout's own `target`: run `cargo xtask` here first, with no
# other build folder set.
#
# Usage: .github/hook-lines.sh
set -euo pipefail

root=$(git rev-parse --show-toplevel)
settings="$root/.claude/settings.json"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
mkdir "$scratch/empty"
status=0
# The path that stands for the null device in a line, where a case gives one.
unopened=

# Runs the line of the event $1 with the payload $2, for a session started in
# the folder $3; what it printed is in `$printed`, to the last newline.
run() {
  local event=$1 payload=$2 project=$3 line code=0
  line=$(jq -er --arg event "$event" '.hooks[$event][0].hooks[0].command' "$settings")
  if [ -n "$unopened" ]; then
    line=${line//\/dev\/null/$unopened}
  fi
  printf '%s' "$payload" | CLAUDE_PROJECT_DIR="$project" sh -c "$line" > "$scratch/out" 2> "$scratch/err" || code=$?
  printed=$(cat "$scratch/out"; printf .)
  printed=${printed%.}
  if [ "$code" != 0 ]; then
    echo "the line of $event exited $code, and a hook's line always exits 0" >&2
    status=1
  fi
  if [ -z "$unopened" ] && [ -s "$scratch/err" ]; then
    echo "the line of $event wrote on standard error, and a hook's line writes nothing there: $(cat "$scratch/err")" >&2
    status=1
  fi
}

# Holds what the last line printed, or the part of it that `jq` reads by $3,
# to $2; $1 says which case it is.
expect() {
  local what=$1 wanted=$2 got=$printed
  if [ $# = 3 ]; then
    got=$(printf '%s' "$printed" | jq -r "$3" 2> /dev/null || true)
  fi
  if [ "$got" != "$wanted" ]; then
    echo "$what: expected \`$wanted\`, and the line gave \`$got\`" >&2
    status=1
  fi
}

payload() {
  jq -cn --arg command "$1" --arg cwd "$root" \
    '{hook_event_name: "PreToolUse", tool_name: "Bash", tool_input: {command: $command}, cwd: $cwd}'
}
forced=$(payload 'git push --force origin HEAD')
plain=$(payload 'git status')

# With no tool in the session's folder each line does nothing: first with no
# build folder named, then with one named that holds a program in the tool's
# place, which a line that ran it would let speak.
mkdir -p "$scratch/other/debug"
printf '#!/bin/sh\necho taken\n' > "$scratch/other/debug/xtask"
chmod +x "$scratch/other/debug/xtask"
unset CARGO_TARGET_DIR
for named in "no build folder named" "another build folder named"; do
  run SessionStart '{"source":"startup"}' "$scratch/empty"
  expect "the start, with no tool, $named" ""
  run PreToolUse "$forced" "$scratch/empty"
  expect "the guard, with no tool, $named" ""
  run Stop '{"stop_hook_active":false}' "$scratch/empty"
  expect "the stop, with no tool, $named" ""
  export CARGO_TARGET_DIR="$scratch/other"
done
unset CARGO_TARGET_DIR

# Where the null device cannot be opened each line still exits 0 and prints
# nothing.
unopened="$scratch/no-such-folder/null"
for event in SessionStart PreToolUse Stop; do
  run "$event" '{}' "$scratch/empty"
  expect "the line of $event, where the null device cannot be opened" ""
done
unopened=

# With a program in the tool's place that fails, as a tool built before it had
# `hook` does, each line does nothing: it passes on neither the program's
# exit nor its words.
mkdir -p "$scratch/failing/target/debug"
printf '#!/bin/sh\necho "words on standard output"\necho "words on standard error" >&2\nexit 2\n' \
  > "$scratch/failing/target/debug/xtask"
chmod +x "$scratch/failing/target/debug/xtask"
run SessionStart '{"source":"startup"}' "$scratch/failing"
expect "the start, with a tool that fails" ""
run PreToolUse "$forced" "$scratch/failing"
expect "the guard, with a tool that fails" ""
run Stop '{"stop_hook_active":false}' "$scratch/failing"
expect "the stop, with a tool that fails" ""

tool="$root/target/debug/xtask"
if [ ! -x "$tool" ]; then
  echo "no built tool is at $tool, so the lines cannot be run with one: run \`cargo xtask\` in this checkout first, with no other build folder set" >&2
  exit 1
fi

run PreToolUse "$forced" "$root"
expect "the guard, a forced push" deny .hookSpecificOutput.permissionDecision
run PreToolUse "$plain" "$root"
expect "the guard, a plain command" ""
run PreToolUse 'not json' "$root"
expect "the guard, a payload that is no JSON" true '.systemMessage | startswith("munus: the hook `shell` could not read its payload")'
run Stop '{"stop_hook_active":true}' "$root"
expect "the stop, of a turn a hook already continued" ""
run SessionStart '{"source":"compact"}' "$root"

if [ "$status" = 0 ]; then
  echo "Each hook's line exits 0, does nothing with no tool and with one that fails, and answers with one."
fi
exit "$status"
