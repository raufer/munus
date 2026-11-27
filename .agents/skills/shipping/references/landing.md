# From a pull request that has been read to `main`

How whoever accepts a change lands it: what to settle first, the record,
`cargo xtask land`, the walk it may start, and the report. This file states
no rule. The sixth step of "How a change is made", in `CONTRIBUTING.md`,
says when a change is accepted and who may merge it; `docs/review.md` says
what the record is and who resolves a thread; `GOVERNANCE.md` says what
guards `main` and who merges; the root hub says that a change reaches `main`
by `cargo xtask land`.

## Whose change it is

`land` merges a change that a code owner or Dependabot opened, and refuses
any other for the maintainer. The last sentences of the sixth step of
`CONTRIBUTING.md` say what a change from a person outside waits for, and how
Dependabot's is accepted: read it and accept it as the skill `reviewing`
says, then land it as any other.

## Settle what moved since the read

`docs/review.md`, under "The answers, and the record", says what a record
speaks for, and what becomes of a commit added after a read.

```sh
gh pr view <n> --json headRefOid,isDraft,mergeStateStatus
git log <the commit that was read>..<the head> --oneline      # in a clone of the change: what was added since
```

Have each commit added since read, a merge of `main` among them, for what it
changed, before the record names the head.

**Review threads.** The same section says who answers a thread and who
resolves it. `land` gives each open thread as a finding at the thread's
own file and line.

## Ready, and the record

A pull request is a draft until it has been read, as the fifth step of
`CONTRIBUTING.md` says. Once you accept it:

```sh
gh pr ready <n>                           # `land` refuses a draft, and marks nothing ready itself
gh pr comment <n> --body-file <file>      # the record, as `answering.md` of the skill `reviewing` writes it
```

`docs/review.md` gives the record's first line, the only one `land` reads,
and says what that line shows. Write the head's full commit, all forty
characters: `gh pr view <n> --json headRefOid --jq .headRefOid` prints it.
Post the record as a comment of its own and never edit it; when the head
moves, post another.

## The merge's message

The pull request is squashed, so write the one message of its commit: what
the change is and why, as the tree is written. Put it in a file outside the
checkout, since `land` runs only from a checkout that holds nothing but
`main`. The text of `tools/xtask/src/args/land/message.rs` says what `land`
does with the file and when it refuses it:

- leave out every `Test-Change` and `Known-Finding` line: `land` gathers
  them from the pull request's own commits;
- end the file with the last line that "Who answers for a contribution", in
  `CONTRIBUTING.md`, gives for the commits of whoever wrote the change, in a
  paragraph of its own.

The subject is the pull request's title and its number, which `land` adds:
correct the title on GitHub first if it is not a commit's title.

## `cargo xtask land`

Run it from a clean checkout of `main`, never from the change's branch: it
is the `land` of `main` that must judge the change.

```sh
git switch main
git pull --ff-only
cargo xtask doctor --land                               # once on a machine: `gh` starts
cargo xtask land <n> --message <file> --check           # every check, and no merge
cargo xtask land <n> --message <file>                   # merges at the head it checked
```

The text of `tools/xtask/src/args/land.rs` tables the checks in their order.
Its exits are those of `tools/AGENTS.md`:

| Exit | It means | Do |
|---|---|---|
| 0 | merged: `merged=<commit>` on standard output; under `--check`, `would-merge=<head>` | read the notes on standard error |
| 1 | refused: one finding, `[land] path:line: what — fix: the move` | make the move, and run it again |
| 2 | `gh` or git failed: nothing is known | run the command the line names; if it says the merge's outcome is not known, read the pull request's state before anything else |

Read a finding's place: it is where the fact lives, the page that states the
rule, a thread's own line, or the line of the message's file. A finding at
`GOVERNANCE.md` gives GitHub's own words for a merge it refused.

`land` reads the pull request from GitHub alone and writes nothing on the
machine. It passes the owners' bypass only for a change of Dependabot's to
a held path, and says so in a note: `GOVERNANCE.md`, under "Who merges",
grants it there.

## The walk

`docs/kit.md`, under "Walking the model and the kernel", says when `land`
starts the walk of the model and the kernel, and who reads its run. `land` prints `walk=`
and does not wait.

```sh
gh run list --workflow ci.yml --event workflow_dispatch --limit 1     # the run that was started
gh run watch <id>                                                     # until it ends
gh run view <id> --log-failed                                         # a red walk: the seed, the step, what each side gave
gh run download <id>                                                  # the walks it kept
```

A walk that failed found a step on which the model and the kernel differ.
The same section of `docs/kit.md` says how to replay it and how to walk its
seed again. `docs/review.md` says what such a difference is and that nobody
chooses between the two sides in passing: report it, with the seed and the
step, as an issue.

## The report

When the change is on `main`, tell whoever asked for it:

- the pull request, and the merge's commit that `land` printed;
- each finding of the read with its answer, as the record lists them;
- each note that `land` printed: a trailer no stage read, the bypass;
- the walk's run, if one was started, and its result once it ends;
- what waits for a person: a change `land` refused for the maintainer, an
  issue that a finding was left with, a red walk.
