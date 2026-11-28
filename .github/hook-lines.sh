#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Runs each line of `.claude/settings.json` that runs a hook, as a session's
# host runs it: a shell line, with the event's payload on standard input and
# the folder the session started in in `CLAUDE_PROJECT_DIR`.
#
#   with no built tool   each line exits 0; the start's says that the hooks
#                        are off, and the other two say nothing
#   with the tool        the guard refuses a forced push and passes a plain
#                        command; a stop that a hook already continued says
#                        nothing; a payload that is no JSON is a line for
#                        the person; every line exits 0
#
# No test of the tool may start a program, so this script is what runs the
# lines; the tests of `tools/xtask/tests/hook/` hold their text. It starts no
# session of an agent. It needs `jq`, and for its second half the tool built
# in this checkout, under the build folder in use: run `cargo xtask` first.
#
# Usage: .github/hook-lines.sh
set -euo pipefail

root=$(git rev-parse --show-toplevel)
settings="$root/.claude/settings.json"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
mkdir "$scratch/empty"
status=0

# Runs the line of the event $1 with the payload $2, under the build folder
# $3, or the one in use where $3 is empty; what it printed is in `$printed`.
run() {
  local event=$1 payload=$2 target=$3 line code=0
  line=$(jq -er --arg event "$event" '.hooks[$event][0].hooks[0].command' "$settings")
  if [ -n "$target" ]; then
    printf '%s' "$payload" | CLAUDE_PROJECT_DIR="$root" CARGO_TARGET_DIR="$target" sh -c "$line" > "$scratch/out" || code=$?
  else
    printf '%s' "$payload" | CLAUDE_PROJECT_DIR="$root" sh -c "$line" > "$scratch/out" || code=$?
  fi
  printed=$(cat "$scratch/out")
  if [ "$code" != 0 ]; then
    echo "the line of $event exited $code, and a hook's line always exits 0" >&2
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

run SessionStart '{"source":"startup"}' "$scratch/empty"
expect "the start, with no tool" "munus: the hooks of this checkout are off: no built tool is at $scratch/empty/debug/xtask. Run cargo xtask here to build it. A build folder that is set for one command, or in the configuration of cargo, is not seen."
run PreToolUse "$forced" "$scratch/empty"
expect "the guard, with no tool" ""
run Stop '{"stop_hook_active":false}' "$scratch/empty"
expect "the stop, with no tool" ""

tool="${CARGO_TARGET_DIR:-$root/target}/debug/xtask"
if [ ! -x "$tool" ]; then
  echo "no built tool is at $tool, so the lines cannot be run with one: run \`cargo xtask\` in this checkout first" >&2
  exit 1
fi
run PreToolUse "$forced" ""
expect "the guard, a forced push" deny .hookSpecificOutput.permissionDecision
run PreToolUse "$plain" ""
expect "the guard, a plain command" ""
run PreToolUse 'not json' ""
expect "the guard, a payload that is no JSON" true '.systemMessage | startswith("munus: the hook `shell` could not read its payload")'
run Stop '{"stop_hook_active":true}' ""
expect "the stop, of a turn a hook already continued" ""
run SessionStart '{"source":"compact"}' ""

if [ "$status" = 0 ]; then
  echo "Each hook's line exits 0, passes with no tool, and answers with one."
fi
exit "$status"
