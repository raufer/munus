---
name: guides
description: >-
  How the guides are written and kept true: the hubs (AGENTS.md), their
  form, classes, allowances and generated lines, and the skills under
  .agents/skills. Use when editing any AGENTS.md or SKILL.md, when a change
  makes a hub untrue, when a crate, folder or member is added, or when
  verify reports GUIDE-001 to GUIDE-004, or [gen] on a hub.
metadata:
  globs: "**/AGENTS.md .agents/skills/** crates/map.toml tools/xtask/src/stages/guides/**"
---

# Guides

A guide is what an agent reads before it works here: the hubs, each an
`AGENTS.md`, and the skills under `.agents/skills/`. A hub holds the rules of
its folder, its words and its commands. A skill says how to work by them,
with examples. The root hub states the rules on hubs, and `tools/AGENTS.md`
says what holds them; this skill says how to write a guide that passes.

## The two kinds, and what goes where

| The fact | Its home |
|---|---|
| a rule that holds in a folder, its reason and what holds it | that folder's hub, `## Rules` |
| a word of a folder and its one meaning | that folder's hub, `## Language` |
| a command that runs there | that folder's hub, `## Commands` |
| what a thing under the folder is | its own first doc line, which `cargo xtask gen` copies into the hub's map |
| how to meet a rule, with a worked example | a skill, in a reference |
| why a rule exists, at length | the code or document that holds it |

One home for each fact. A skill points at a rule's one home, a hub or the
page that states it, and never restates it; a hub never explains at length.

## When to change a guide

- **In the change that makes it untrue.** A rule, a word, a command or a path
  that the change moves is corrected in the same change.
- **In the change that adds a folder that must have a hub.** The root hub
  says where one is required, and `GUIDE-003` finds a missing one.
- **Not otherwise.** A guide that is true and within its allowance is left
  alone.

## Which reference

| You are | Load |
|---|---|
| writing or changing a hub; a finding of `GUIDE-001`, `GUIDE-003` or `[gen]`, or of `GUIDE-002` on a hub | [`hubs.md`](references/hubs.md) |
| writing or changing a skill or one of its references; a finding of `GUIDE-004`, or of `GUIDE-002` on a skill's index | [`skills.md`](references/skills.md) |

## Judging a change to a guide

```sh
cargo xtask gen                  # writes each hub's generated first line and map
cargo xtask verify --fast        # among the lints, `guides`: every hub above a changed path, each skill that holds one
```

The stage `guides` judges the hubs, and of a skill its index's name and
allowance. No stage reads the rest of a skill: `skills.md` says how to hold
it true by hand. A laptop's run judges the hubs above a changed path and
each skill that holds one; CI judges every hub and every skill.

## Never

- Never edit a line between `<!-- begin generated … -->` and
  `<!-- end generated … -->`. Change its source, and run `cargo xtask gen`.
- Never cut a guide to fit its allowance by removing what is true and
  needed. Move a fact to its one home, or say it in fewer words.
- Never write in a guide what the code does not do, a date, a to-do mark,
  or the history of a change.
