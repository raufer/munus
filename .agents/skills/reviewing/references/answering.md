# Answering a read, accepting a change, and the record

How the author of a change answers the findings of a read, how whoever
accepts the change goes about it, and how the record is written. This file
states no rule. The sixth step of "How a change is made", in
`CONTRIBUTING.md`, says when a change is accepted and what the record
holds. The review standard, `docs/review.md`, says under "The answers, and
the record" when each answer fits, what it names, and what whoever accepts
reads.

## Answering

Take the report's findings one by one, and give each the answer that the
standard says fits it.

| For | Do |
|---|---|
| a fix | Make a commit of its own, so that the answer can name it, and run `cargo xtask verify` before you push it. `CONTRIBUTING.md`, under "Who answers for a contribution", gives the form of a commit. |
| a fix that changes a test | `changing-tests.md` of the skill `writing-tests` says how a change answers for a test. |
| a decline | Find the line or the rule that shows the reason: `cargo xtask explain ID` prints a lint's rule and what holds it. |
| a finding left with a home | `gh issue create --title '<what is owed>' --body-file <file>` opens the issue that the answer names. |
| the commits made after the read | `git log <the commit read>..HEAD --oneline` lists them; the standard says what becomes of them. |

Write each answer for someone who was not there: what changed, or why
nothing did.

## Accepting

1. Read the report, and each answer beside its finding: `git show <commit>`
   for a fix, the line or the rule for a decline, the issue or the line of
   the tree for a home.
2. Plant your faults, as `reading.md` says how.
3. Write the record to a file, in the form below.
4. Hand on: `landing.md` of the skill `shipping` gives the last steps in
   their one order, the posting of the record among them.

## The record

The record is a comment on the pull request. This file gives its form;
`landing.md` of the skill `shipping` says when it is posted, and with which
command.

The step says what it holds: the exact commit, and each finding with its
answer. `docs/review.md` gives its first line, which `cargo xtask land`
reads, and says what that line shows. Here is one that also says who read
the change and which faults were planted, as a record may:

```markdown
Accepted at `<the commit's full id>`, read by <who read it>.

| Finding | Answer |
|---|---|
| <file>:<line>: <what was found> | fixed in `<commit>` |
| <file>:<line>: <what was found> | declined: <the reason> |
| <file>:<line>: <what was found> | left with <the issue, or the line of the tree> |

| Fault planted | The test that failed |
|---|---|
| <what was taken out, at file:line> | `<the test's name>` |
```

`CONTRIBUTING.md`, under "Who answers for a contribution", gives the line
that an agent's comment ends with. Read `.github/pull_request_template.md`
for the sections of a description, which the record leaves as they are.
