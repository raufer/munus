# Skills

How a skill is written. A skill tells an agent how to work by the rules of
the tree: what to load first, what to do, what never to do, and a worked
example on `main` for each pattern. It states no rule of its own and
restates none: it points at the rule's one home, a hub or the page that
states it.

## Where it lives

```text
.agents/skills/<name>/SKILL.md               the index
.agents/skills/<name>/references/<topic>.md  the depth, one file for each concern
```

Read `.agents/skills/writing-tests/` as the example of the whole form.
`.claude/skills` is a symbolic link to `.agents/skills`, for a tool that looks
for skills there, and a skill is never written under `.claude/`:
`GUIDE-004` reads the folders directly under `.agents/skills/` and nothing
else, so it sees no skill under `.claude/` in place of the link, and none
inside a skill's folder.

A skill is a held path, in `HELD` of `tools/xtask/src/ci/held.rs`: a change
to one waits for its owner's review, and is read as the sixth step of "How
a change is made", in `CONTRIBUTING.md`, says.

## The front matter

```yaml
---
name: writing-tests
description: >-
  How tests are written here: … Use when planning or writing a test, …
metadata:
  globs: "crates/**/tests/** tools/**/tests/** models/**/tests/**"
---
```

- **`name`** is the folder's name, written plain and once, and none of the
  names that Claude Code keeps, in any case (below). `GUIDE-004` holds
  each.
- **`description`** says what the skill covers, then, after "Use when", the
  moments an agent must load it: a kind of task, a kind of file, a finding
  by its id. An agent reads every skill's description before it opens a
  file, and loads a skill by it alone, so the cue is concrete. A
  description holds at most 500 characters, and all of them together at most
  3,000 tokens.
- **`metadata.globs`** names, as globs separated by spaces, the files the
  skill governs. Each glob matches at least one file on `main`.

## The names Claude Code keeps

Claude Code keeps the names `ship`, `ship-local` and `steward` for commands
of its own, and can load its own command in place of a skill of that name.
`COMMAND_NAMES` in `tools/xtask/src/stages/guides/skills.rs` is the list, and
`GUIDE-004` refuses a skill under a name it holds. The list knows only the
names it holds: when Claude Code keeps another, add it there.

## The settings, `.claude/settings.json`

The file holds two things for a session of Claude Code started in the
repository. Its `env` sets `CLAUDE_CODE_DISABLE_SHIP` to `1`, which turns
those commands off, so that a change lands by `cargo xtask verify`, the read
that `CONTRIBUTING.md` asks for and `cargo xtask land`, and by nothing else.
Its `hooks` wire three events, `SessionStart`, `PreToolUse` of `Bash` and
`Stop`, each to one line that runs `cargo xtask hook` from the tool already
built under the build folder, `CARGO_TARGET_DIR` or else `target/`, and
that passes where there is none. The text of `tools/xtask/src/args/hook.rs`
says what each hook does and what is left out; Claude Code's published
reference for hooks gives the events and the replies.

No stage reads the file. The tests of `tools/xtask/tests/hook/wiring.rs`
hold it whole to what the tool's own table gives, `.github/hook-lines.sh`
runs each line in CI, and a change to the file runs those tests.

## The index, `SKILL.md`

At most 300 lines and 5,000 tokens, which `GUIDE-002` holds; aim well
under. In this order:

1. what the skill is for, in a few sentences, and where its rules are
   stated;
2. what to do before writing, as numbered steps, the first being the hubs
   to read;
3. a table, "You are … / Load …", from a task to the one reference it needs;
4. the lints that hold the skill's subject, each with where its cases are;
5. the commands that judge the work, each run once as written;
6. what never to do, each with what it costs.

## A reference

At most 500 lines and 8,000 tokens; aim well under. It opens with a sentence
that says what it covers and where the rules are stated. Each pattern then
has a heading, the how in a few sentences, and a file on `main` to read, with
what to read in it: a type, a function, a test by its name. A short excerpt
of that file is quoted only where its exact text is the point.

## What makes a skill true

The stage `guides` reads of a skill its index alone, for its `name`
(`GUIDE-004`) and its allowance (`GUIDE-002`); the cases of both are in
`tools/xtask/tests/verify/cases/guides/`. It reads no reference, and no
path, command or lint id that a skill names. So the author holds each of
these, and runs the commands below before the change is pushed.

- **Every path exists on `main`.** Name a path from the root in a code span,
  and a link relative to the file.
- **Every command runs as written,** from the root unless it says otherwise.
  Run each one.
- **Every lint id is one in use,** an entry that `cargo xtask explain`
  answers, as `GUIDE-001` resolves ids in a hub.
- **No rule is restated from a hub.** Search the hubs for each rule the
  skill states; where a hub holds it, replace the sentence with a pointer.
- **Within the allowance,** where no stage holds it: a reference's, and a
  description's. A token is four characters.

```sh
wc -lm .agents/skills/*/SKILL.md .agents/skills/*/references/*.md
grep -rhoE '`[A-Za-z.][A-Za-z0-9_.-]*/[A-Za-z0-9_./-]*`' .agents/skills | tr -d '`' | sort -u | while read -r named; do [ -e "$named" ] || echo "no such path: $named"; done
grep -rhoE '[A-Z][A-Z0-9]*-[0-9]{3}' .agents/skills | sort -u | while read -r id; do cargo xtask explain | grep -q " ${id%-*}-" && ! cargo xtask explain "$id" > /dev/null 2>&1 && echo "no such lint: $id"; done
```

The first prints each file's lines and characters. The second and third
print nothing when every path and every id resolves.

## The voice

Plain, short, full sentences; one word for one thing, the word of the
nearest hub's `## Language`; no date, no history, no to-do mark, no promise.
`CONTRIBUTING.md` is written in it. A skill speaks to an agent that has read
nothing else, so it names each file it means, and never says "as above" of
another file.
