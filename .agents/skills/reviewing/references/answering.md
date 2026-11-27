# Answering a read, accepting a change, and the record

How the author of a change answers the findings of a read, what whoever
accepts the change does, and how the record is written. `CONTRIBUTING.md`,
under "How a change is made", states when a change is accepted; the review
standard, `docs/review.md`, states the three answers and the record's form,
under "The answers, and the record".

## An answer for every finding

Every finding gets one of the three answers, and none is passed over.

| The answer | It fits when | What it names |
|---|---|---|
| fixed | the finding is true of the change | the commit that fixes it |
| declined | the finding is wrong about the code, repeats what a stage holds, or is taste | the reason, in a sentence or two, with the line or the rule that shows it |
| left with a named home | the finding is true, and what mends it is outside what the change is for | the issue of the repository, or the line of the tree that states what is owed |

- **Fix in a commit of its own,** so that the answer can name it, and run
  `cargo xtask verify` before you push it. A commit's message keeps the
  form that `CONTRIBUTING.md` gives.
- **Say which commits came after the read:**
  `git log <the commit read>..HEAD --oneline`. The standard has them read
  too, for what they changed.
- **Never answer a finding by weakening the test that shows it.** The skill
  `writing-tests` says what changing a test costs.

Write each answer for someone who was not there: what changed, or why
nothing did.

## Accepting a change

Whoever accepts a change does these, in order:

1. Reads the report, and each answer against its finding: a fix that the
   named commit does make, a decline whose reason holds, a home that exists.
2. Plants faults of their own, as `reading.md` says how, others than those
   the description lists, and sees a test fail for each.
3. Writes the record.

`CONTRIBUTING.md` says which changes are accepted this way, and what a
change to other prose alone needs in its place: for that one, the comment
says who read it, and at which commit.

## The record

The record is one comment on the pull request. Write it to a file, and post
the file:

```sh
gh pr comment <n> --body-file <file>
```

```markdown
Accepted at `<the exact commit>`, read by <who read it>, who wrote none of it.

| Finding | Answer |
|---|---|
| <file>:<line>: <what was found> | fixed in `<commit>` |
| <file>:<line>: <what was found> | declined: <the reason> |
| <file>:<line>: <what was found> | left with <the issue, or the line of the tree> |

| Fault planted | The test that failed |
|---|---|
| <what was taken out, at file:line> | `<the test's name>` |
```

A read that found nothing is recorded too, with "no finding" in place of
the first table. An agent's comment ends with the line that
`CONTRIBUTING.md` gives for an agent's text.

The comment names one commit. When a commit is pushed after it, the record
no longer speaks for the change: read the commit, and write the record
again for the commit that will merge.
