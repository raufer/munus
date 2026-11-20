#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# The canary of the secret scan: before the scan of a change can be trusted,
# the scanner must find a GitHub token and an AWS key pair made for this run,
# each by its own named rule, every time. Each planted line carries a waiver
# mark, and the token sits in an `.svg`, a kind the default configuration
# skips: the canary is found only if neither is honoured.
#
# What each rule needs, from betterleaks 1.10.0's own default configuration
# (`config/betterleaks.toml`) and its filter's entropy
# (`internal/exprruntime/bindings_filter.go`, `shannonEntropy`, over bytes):
#
#   github-pat             `ghp_[0-9a-zA-Z]{36}`; dropped when the entropy of
#                          the match is <= 3.0. Made at >= 4.0.
#   aws-access-token       `\b((?:A3T[A-Z0-9]|AKIA|ASIA|ABIA|ACCA)[A-Z2-7]{16})\b`;
#                          dropped when its entropy is <= 3.0 or it ends in
#                          `EXAMPLE`. Made at >= 3.5, never ending so. It is
#                          reported only with its required component,
#                          `aws-secret-access-key`, within five lines.
#   aws-secret-access-key  `(?i:(?:secret|access|key|token)[ \t\w.-]{0,20}
#                          [\s'"]{0,3})=…([A-Za-z0-9/+=]{40})` then a quote, a
#                          space or the end; dropped when its entropy is
#                          <= 4.0. Made at >= 4.5, on the next line.
#
# The old canary's key had no component, so only `generic-api-key` could
# report it, whose filter drops a value of letters alone, one with a word or
# a stop word in it, one of entropy <= 3.5, or one its tokenizer reads too
# easily: at least one random key in eight was missed.
#
# Each value is random, made for this run, so no fixed string sits in the
# repository for a scanner to learn. Values that fall short of a margin are
# made again, at most twenty times; a try falls short about one time in nine,
# so twenty in a row never do (about 1e-19).
#
# Usage: .github/secrets-canary.sh <folder> <betterleaks arguments...>
set -euo pipefail

folder=$1
shift

# The scanner's entropy of a value, over its bytes.
entropy() {
  LC_ALL=C awk -v s="$1" 'BEGIN {
    n = length(s)
    for (i = 1; i <= n; i++) count[substr(s, i, 1)]++
    for (c in count) { p = count[c] / n; h -= p * log(p) / log(2) }
    printf "%.4f", h
  }'
}

# Whether an entropy is at least a margin.
at_least() {
  LC_ALL=C awk -v h="$1" -v m="$2" 'BEGIN { exit !(h >= m) }'
}

made=0
for try in $(seq 1 20); do
  alnum=$(openssl rand -base64 96 | tr -dc 'A-Za-z0-9')
  base32=$(openssl rand -base64 96 | tr -dc 'A-Z2-7')
  base64=$(openssl rand -base64 96 | tr -dc 'A-Za-z0-9/+')
  token="ghp_${alnum:0:36}"
  key="AKIA${base32:0:16}"
  secret="${base64:0:40}"
  if [[ $token =~ ^ghp_[0-9a-zA-Z]{36}$ ]] && at_least "$(entropy "$token")" 4.0 \
    && [[ $key =~ ^AKIA[A-Z2-7]{16}$ ]] && [[ $key != *EXAMPLE ]] && at_least "$(entropy "$key")" 3.5 \
    && [[ $secret =~ ^[A-Za-z0-9/+]{40}$ ]] && at_least "$(entropy "$secret")" 4.5; then
    made=$try
    break
  fi
done
if [ "$made" = 0 ]; then
  echo "::error title=secrets::the canary could not make a token and a key above their rules' entropy in twenty tries: the scan cannot be trusted"
  exit 1
fi

mkdir -p "$folder"
printf 'GITHUB_TOKEN = "%s" # gitleaks:allow\n' "$token" > "$folder/token.svg"
printf 'aws_access_key_id = %s # betterleaks:allow\naws_secret_access_key = %s # betterleaks:allow\n' \
  "$key" "$secret" > "$folder/key.txt"
report="$folder.json"
code=0
betterleaks dir "$folder" "$@" --report-format json --report-path "$report" || code=$?
found=$(jq -c '[.[] | (.File | split("/") | last) + ": " + .RuleID] | unique' "$report" 2>/dev/null || echo '[]')
rm -rf "$folder" "$report"
echo "The canary: made in ${made} try(s); betterleaks exited $code and found $found."
if [ "$code" = 0 ] || ! jq -e 'any(. == "token.svg: github-pat") and any(. == "key.txt: aws-access-token")' <<< "$found" > /dev/null; then
  echo "::error title=secrets::betterleaks missed a GitHub token (github-pat) or an AWS key pair (aws-access-token) made for this run, each with a waiver, the token in an image's name (exit $code, found $found): the scan cannot be trusted"
  exit 1
fi
