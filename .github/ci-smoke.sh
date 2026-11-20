#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# The smoke test of the gate: proves, on the repository itself, that `ci-ok`
# goes red for each way a change must fail, and green on a change that breaks
# nothing, which is the only run that proves it can go green. Run it after any
# change to `.github/` or to `tools/xtask/src/ci/`.
#
# It opens a throwaway draft pull request against BASE (the branch you are on,
# by default) for each case, one commit on top of it:
#
#   lint     a call of `unwrap`, which Clippy denies: a finding of `verify`
#   test     a test that fails
#   itest    a fault in `replay`'s source that only its integration tests
#            catch, which a run selected by the change would miss
#   tool     a tool's committed checksum altered: a tool that fails to install
#   skipped  the job `verify` turned off in the workflow: a due job skipped
#   green    a line of a comment in the readme: nothing breaks
#
# It waits on `ci-ok` itself for each, prints the results with the first lines
# of each red run that say why, then removes its worktrees, closes the pull
# requests and deletes their branches, whatever happened. It exits 0 when each
# result is the one expected. It needs `gh`, signed in with the right to push a
# branch and open a pull request, and the bash of macOS will do.
#
# Usage: .github/ci-smoke.sh [BASE]
set -euo pipefail

base=${1:-$(git rev-parse --abbrev-ref HEAD)}
stamp=$(date -u +%Y%m%d%H%M%S)
scratch=$(mktemp -d)
cases=(lint test itest tool skipped green)
expected=(fail fail fail fail fail pass)
pulls=()
results=()

cleanup() {
  for name in "${cases[@]}"; do
    git worktree remove --force "$scratch/$name" > /dev/null 2>&1 || true
  done
  rm -rf "$scratch"
  for index in ${pulls[@]+"${!pulls[@]}"}; do
    branch="smoke/${cases[$index]}-$stamp"
    gh pr close "${pulls[$index]}" --comment "The smoke test of the gate is done." > /dev/null 2>&1 \
      || echo "could not close pull request ${pulls[$index]}: close it by hand" >&2
    git push --quiet origin --delete "$branch" > /dev/null 2>&1 \
      || echo "could not delete the branch $branch on the remote: delete it by hand" >&2
    git branch --quiet -D "$branch" > /dev/null 2>&1 || true
  done
}
trap cleanup EXIT

# Replaces the first line of `file` that holds `old` with `new`, or fails.
swap() {
  local file=$1 old=$2 new=$3
  grep -qF -- "$old" "$file" || { echo "the plant cannot find its line in $file" >&2; exit 1; }
  OLD=$old NEW=$new perl -i -pe 'if (!$done && index($_, $ENV{OLD}) >= 0) { s/\Q$ENV{OLD}\E/$ENV{NEW}/; $done = 1 }' "$file"
}

plant() {
  local name=$1 tree=$2
  case "$name" in
    lint)
      printf '\n/// Planted by the smoke test of the gate: Clippy denies `unwrap`.\n#[must_use]\npub fn planted() -> u32 {\n    "1".parse().unwrap()\n}\n' >> "$tree/crates/wire/src/lib.rs"
      ;;
    test)
      printf '\n#[cfg(test)]\nmod planted {\n    #[test]\n    fn the_smoke_test_of_the_gate_plants_a_test_that_fails() {\n        assert_eq!(env!("CARGO_PKG_NAME"), "planted");\n    }\n}\n' >> "$tree/crates/wire/src/lib.rs"
      ;;
    itest)
      swap "$tree/tools/replay/src/replay.rs" '    order.extend(others);' '    drop(others);'
      ;;
    tool)
      swap "$tree/tools/xtask/Cargo.toml" 'jscpd = "sha256:' 'jscpd = "sha256:0'
      ;;
    skipped)
      swap "$tree/.github/workflows/ci.yml" "if: \${{ contains(needs.plan.outputs.due, 'verify') }}" 'if: ${{ false }}'
      ;;
    green)
      printf '\n<!-- The smoke test of the gate changed this line. -->\n' >> "$tree/README.md"
      ;;
  esac
}

git fetch --quiet origin "$base"
for index in "${!cases[@]}"; do
  name=${cases[$index]}
  branch="smoke/$name-$stamp"
  git worktree add --quiet -b "$branch" "$scratch/$name" "origin/$base"
  plant "$name" "$scratch/$name"
  git -C "$scratch/$name" -c core.hooksPath=/dev/null commit --quiet --all \
    --message "test(ci): the smoke test of the gate plants a $name case"
  git -C "$scratch/$name" push --quiet origin "$branch"
  pulls[$index]=$(gh pr create --draft --base "$base" --head "$branch" \
    --title "Planted failure, the smoke test of the gate: $name (expected ${expected[$index]})" \
    --body "A throwaway pull request of \`.github/ci-smoke.sh\`, which closes it and deletes its branch.")
  echo "$name: ${pulls[$index]}"
done

# Each pull request's `ci-ok`, polled every thirty seconds for at most an
# hour.
for index in "${!cases[@]}"; do
  bucket=pending
  for _ in $(seq 120); do
    bucket=$(gh pr checks "${pulls[$index]}" --json name,bucket --jq '.[] | select(.name == "ci-ok") | .bucket' 2>/dev/null || true)
    case "$bucket" in
      pass | fail | cancel | skipping) break ;;
      *) sleep 30 ;;
    esac
  done
  results[$index]=${bucket:-missing}
done

status=0
echo
echo "case     expected  ci-ok     pull request"
for index in "${!cases[@]}"; do
  mark=ok
  if [ "${results[$index]}" != "${expected[$index]}" ]; then
    mark=WRONG
    status=1
  fi
  printf '%-8s %-9s %-9s %s %s\n' "${cases[$index]}" "${expected[$index]}" "${results[$index]}" "${pulls[$index]}" "$mark"
  if [ "${results[$index]}" = fail ]; then
    run=$(gh pr checks "${pulls[$index]}" --json name,link --jq '.[] | select(.name == "ci-ok") | .link' | sed -E 's#.*/runs/([0-9]+)/.*#\1#')
    if [ -n "$run" ]; then
      gh run view "$run" --log-failed 2>/dev/null \
        | grep -oE '\[[A-Za-z0-9:_/.-]+\] [^ ]+:[0-9]+: .*|##\[error\]a failed tool: .*' | sort -u | head -n 4 | sed 's/^/         /' || true
    fi
  fi
done
exit "$status"
