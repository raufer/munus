---
name: shipping
description: >-
  How a finished branch reaches main: verify, the commit and its trailers,
  the push, the draft pull request, the read, a red or cancelled ci-ok, a
  branch behind main, review threads, the record, cargo xtask land, the
  walk it starts, and the report. Use when a change is ready to push, when
  a pull request waits to be merged, when ci-ok is red or was cancelled,
  when a branch is behind main, or when cargo xtask land gives a [land]
  finding.
metadata:
  globs: "tools/xtask/src/args/land.rs tools/xtask/src/args/land/** .github/pull_request_template.md"
---

# Shipping

How a finished change goes from its branch to `main`. This skill states no
rule: each step below names the page that holds its rule, and says how to
meet it, with its commands. The root hub, [`AGENTS.md`](../../../AGENTS.md),
says that a change reaches `main` by `cargo xtask land`;
[`CONTRIBUTING.md`](../../../CONTRIBUTING.md), under "How a change is made",
gives the steps of a change and when it is accepted;
[`GOVERNANCE.md`](../../../GOVERNANCE.md) says what guards `main` and who
merges; and the review standard, [`docs/review.md`](../../../docs/review.md),
says what a read, an answer and a record are.

## Before you ship

1. Read the root hub, `CONTRIBUTING.md` and `GOVERNANCE.md`, whole, and the
   hub nearest the files you changed.
2. Know which part is yours. Whoever wrote a change pushes it, opens its
   pull request and answers its read. Someone who wrote none of it reads
   it, and whoever accepts it writes the record and lands it: the sixth
   step of `CONTRIBUTING.md` says who may do which.
3. Load the reference for where the change stands.

## Which reference

| You are | Load |
|---|---|
| taking a finished branch to a pull request that can be read: the commit, the push, the description, `ci-ok` | [`to-a-pull-request.md`](references/to-a-pull-request.md) |
| taking a pull request that has been read to `main`: what moved since the read, threads, the record, `cargo xtask land`, the walk, the report | [`landing.md`](references/landing.md) |
| reading a change, answering a read, or accepting one | the skill [`reviewing`](../reviewing/SKILL.md) |

## What holds a landing

`cargo xtask land` makes its checks in one order, which the text of
`tools/xtask/src/args/land.rs` tables, and gives the first that fails as a
finding under the id `land`, whose fix is the move that clears it.
`cargo xtask explain land` prints the rule. The cases are the tests of
`tools/xtask/tests/land/`, one module for each check. GitHub holds `ci-ok`
and an up-to-date branch itself, as `GOVERNANCE.md` says. `tools/AGENTS.md`
says, in its rule on `land`, what nothing holds.

## Commands

```sh
cargo xtask verify                                # judges the change, before each push
gh pr create --draft --body-file <file>           # the pull request, a draft, its description from a file
gh pr checks <n> --watch                          # until `ci-ok` answers
gh run view <id> --log-failed                     # a red run's failed steps
gh run rerun <id>                                 # a cancelled run, again
cargo xtask doctor --land                         # `gh` starts, before the first landing on a machine
cargo xtask land <n> --message <file> --check     # every check, and no merge
cargo xtask land <n> --message <file>             # merges, or refuses with the move
```

## What a session's hooks say

A session of Claude Code started in a checkout runs the hooks of
`.claude/settings.json`; `skills.md` of the skill `guides` says what they
are. A hook holds nothing: it brings a step of this skill forward.

- **At a stop, on a branch,** the lints run once for each state of the
  tree. Findings come back as one more round: mend them and run
  `cargo xtask verify --fast` yourself, since the next stop of the turn
  judges nothing. A green tree that holds work not committed, or commits
  not pushed, is told so once: go on by `to-a-pull-request.md` when the
  change is finished.
- **Before a shell command,** one of four refusals names the page that
  states its rule, and the move. Make the move, and never another spelling
  of the command.
- **At a start, and after a compaction,** the rules of the hubs above what
  the branch changes are restated. They are the hubs' own: read the hub.

## Never

- Never commit to `main`, and never push to it: a change arrives by pull
  request, and GitHub refuses the rest.
- Never rebase or force-push a branch that has been pushed: a read names
  commits, and a rebase leaves it naming none.
- Never edit the title or the description while a run of `ci-ok` is going,
  and never write the record there: an edit cancels the run in flight and
  starts another. Where the title must be corrected, do it before the
  record and the last wait, and wait for the run it starts, as `landing.md`
  says.
- Never merge by hand what `land` refuses. Its refusal names the move; a
  merge by hand skips every check that was left.
- Never run `land` from the change's own branch: it would be the change's
  `land`, and it refuses.
- Never land a change you wrote, and never one from a person outside: the
  first rests on someone else's read, and the second waits for the
  maintainer.
- Never approve a review to get a merge through: `GOVERNANCE.md`, under
  "Who merges", says that an agent approves none.
- Never resolve a thread that you answered: `docs/review.md` says who
  resolves it.
