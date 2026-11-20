#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# The smoke test of the gate: proves, on the repository itself, that `ci-ok`
# goes red on a lint finding and on a failing test, and green on a change that
# breaks nothing, which is the only run that proves it can go green. Run it
# after any change to `.github/` or to `tools/xtask/src/ci/`.
#
# It opens three throwaway draft pull requests against BASE (the branch you are
# on, by default), each one commit on top of it: `lint` (a call of `unwrap`,
# which Clippy denies), `test` (a test that fails) and `green` (a line of a
# comment in the readme). It waits on `ci-ok` itself for each, prints the
# three results with the first findings of each red run, then closes the pull
# requests and deletes their branches, whatever happened. It exits 0 when each
# result is the one expected. It needs `gh`, signed in with the right to push
# a branch and open a pull request, and a clean working tree.
#
# Usage: .github/ci-smoke.sh [BASE]
set -euo pipefail

base=${1:-$(git rev-parse --abbrev-ref HEAD)}
stamp=$(date -u +%Y%m%d%H%M%S)
scratch=$(mktemp -d)
cases=(lint test green)
expected=(fail fail pass)
pulls=()
results=()

cleanup() {
  for index in ${pulls[@]+"${!pulls[@]}"}; do
    gh pr close "${pulls[$index]}" --delete-branch --comment "The smoke test of the gate is done." > /dev/null 2>&1 \
      || echo "could not close pull request ${pulls[$index]}: close it and delete smoke/${cases[$index]}-$stamp by hand" >&2
  done
  for name in "${cases[@]}"; do
    git worktree remove --force "$scratch/$name" > /dev/null 2>&1 || true
  done
  rm -rf "$scratch"
}
trap cleanup EXIT

plant() {
  local name=$1 tree=$2
  case "$name" in
    lint)
      printf '\n/// Planted by the smoke test of the gate: Clippy denies `unwrap`.\n#[must_use]\npub fn planted() -> u32 {\n    "1".parse().unwrap()\n}\n' >> "$tree/crates/wire/src/lib.rs"
      ;;
    test)
      printf '\n#[cfg(test)]\nmod planted {\n    #[test]\n    fn the_smoke_test_of_the_gate_plants_a_test_that_fails() {\n        assert_eq!(env!("CARGO_PKG_NAME"), "planted");\n    }\n}\n' >> "$tree/crates/wire/src/lib.rs"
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

# Each pull request's `ci-ok`, polled every thirty seconds for at most ninety
# minutes: a cold run builds every tool.
for index in "${!cases[@]}"; do
  bucket=pending
  for _ in $(seq 180); do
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
echo "case   expected  ci-ok     pull request"
for index in "${!cases[@]}"; do
  mark=ok
  if [ "${results[$index]}" != "${expected[$index]}" ]; then
    mark=WRONG
    status=1
  fi
  printf '%-6s %-9s %-9s %s %s\n' "${cases[$index]}" "${expected[$index]}" "${results[$index]}" "${pulls[$index]}" "$mark"
  if [ "${results[$index]}" = fail ]; then
    run=$(gh pr checks "${pulls[$index]}" --json name,link --jq '.[] | select(.name == "verify") | .link' | sed -E 's#.*/runs/([0-9]+)/.*#\1#')
    if [ -n "$run" ]; then
      gh run view "$run" --log-failed 2>/dev/null \
        | grep -oE '\[[A-Za-z0-9:_/.-]+\] [^ ]+:[0-9]+: .*' | head -n 3 | sed 's/^/       /' || true
    fi
  fi
done
exit "$status"
