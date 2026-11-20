# Words: doc comments, comments, names, messages

How the words in code are written. Code is read by people and agents who
have read nothing else, so each word means one thing, and the hubs say which.

## Doc comments

Every public item is documented: `missing_docs` and the rustdoc lints of the
root `Cargo.toml` deny the rest, and a broken intra-doc link fails too.

- **The first line is one sentence, in the third person and the present
  tense:** "Returns…", "Reads…", "Holds…", "Names…". It says what the item
  does or is, not how.
- **A function that can fail says when, under `# Errors`.**
- **A public item of a published crate shows its use under `# Examples`,** in
  a block that runs as a doc test. Read `ExitClass` in `crates/wire/src/exit.rs`
  and `Clock` in `crates/cli/cli/src/answer.rs`; run them with
  `cargo test --doc -p munus-wire`.
- **Link what you name:** `` [`Outcome`] ``, `` [`crate::stages::standard`] ``.
  rustdoc resolves each link, so a link to a renamed item fails the stage
  `rustdoc`.
- **A word of the specification cites its section,** as the kernel does:
  `/// A task, in its position (§4.5).` in
  `crates/contexts/plane/domain/kernel/src/shape/task.rs`.

A module's `//!` block says what the module holds and why it is shaped so.
`modules.md` says how its first line is used. A test's doc comment has a form
of its own, its scenario and its expected behavior, which the reference
`docstrings.md` of [`writing-tests`](../../writing-tests/references/docstrings.md)
gives.

## Comments

A comment says why, never what. Read the two comments on attributes in
`crates/contexts/plane/domain/kernel/src/lib.rs`: each says what the line
protects and why, and neither repeats the code.

Never leave a to-do mark, a date, a name of a person, or a note of history in
code. What is not done is not written; what changed is the commit's.

## Names

- **Use the words of the nearest hub's `## Language`,** with the meaning it
  gives, and none that its "Never says" or "Synonyms to avoid" lists. Read the
  `## Language` of `crates/wire/AGENTS.md`: an `Output` is never a response,
  and an `ExitClass` never a status.
- **A word of the plane comes from the specification,** and has one type in
  the kernel: `crates/contexts/plane/AGENTS.md` says how a word enters, and
  `WORDS` in `crates/contexts/plane/domain/kernel/src/shape/mod.rs` lists
  each type.
- **One word for one thing.** Two names for one thing read as two things; one
  name for two things hides one of them.
- **A crate's word is its folder's name,** and the code names a crate by its
  word (`wire::`, `cli::`). `crates/AGENTS.md` says how its package is named.
- **A type is a noun, a function says what it returns or does.** A predicate
  reads as a question: `exists`, `covers`, `watched`.

## The message of a finding

A finding is one line, in the form that `tools/AGENTS.md` states, and its
words follow the rule there. Build it with `Finding::new` of
`tools/xtask/src/finding.rs`: the id, the path from the root, the line, what
happened, and the fix.

Read the messages in `tools/xtask/src/stages/nextest/switched.rs` and
`tools/xtask/src/stages/guides/claims.rs`:

- the message says what happened, with the value it found in backticks:
  "The link `{target}` leads to nothing: no file or folder is at `{resolved}`";
- the fix says what to do, as an order the reader can carry out without
  reading anything else: "Point the link at the present path of what it
  names, or remove the line when the thing is gone";
- both are full sentences, and neither blames the reader.

A tool's failure has the same two parts, through `ToolFailure::new`, and its
fix says how to make the tool run.

## Prose in the tree

The same voice holds in every file: plain, short, full sentences; one word
for one thing; nothing dated. `CONTRIBUTING.md` and `docs/versioning.md` are
written in it.
