# Modules and sizes

How a file, a module and a folder of modules are laid out. The sizes are the
root hub's rule; this file says how to stay within them.

## Every file opens the same way

A Rust file's first line is its licence, and its second opens the module's
documentation:

```rust
// SPDX-License-Identifier: Apache-2.0
//! The licence check: `reuse lint`, at the version pinned in this crate's
```

Read `tools/xtask/src/stages/reuse.rs`. The `//!` block says what the module
holds and why it is shaped so, in full sentences. Its first line is one
sentence that stands alone.

A crate's first `//!` line, in its `lib.rs` or else its `main.rs`, is more
than a comment: it is the line its hub opens with, and its line in the map
of the hub above. `cargo xtask gen` copies it there
(`tools/xtask/src/stages/guides/tree.rs` says where each such line comes
from). So write it as the one sentence that says what the crate is. Read
`crates/contexts/plane/domain/kernel/src/lib.rs` and the first line of
`crates/contexts/plane/domain/kernel/AGENTS.md`.

## One module, one thing

A module holds one thing that its `//!` block can name in a sentence. When a
stage holds several lints, each lint is a module of its own, and the
module above lists them. Read `tools/xtask/src/stages/guides/mod.rs`: its
table names `GUIDE-001` in `claims.rs`, `GUIDE-002` in `budget.rs`,
`GUIDE-003` in `shape.rs` and `GUIDE-004` in `skills.rs`, and the shared
reading of the tree is `tree.rs`.

A module's unit tests sit at its end, in `mod tests`. `writing-tests` says
where each kind of test goes.

## Measuring

```sh
wc -l tools/xtask/src/stages/guides/*.rs
```

- `STRUCT-001` counts every line of a file. A file past 500 lines fails.
- `clippy::too_many_lines` counts a function's lines without blank and
  comment lines, at the threshold in `clippy.toml`.
- `STRUCT-006` counts a folder's modules. `tools/xtask/src/rules/size.rs`
  says what counts as one.

## When a file grows past its size

Split it by meaning, never by line count. Keep the module where it is, and
put its parts in a folder of its name beside it:

```text
tools/xtask/src/stages/nextest.rs        the module: what it does, and `pub mod rewrite;`, `pub mod switched;`
tools/xtask/src/stages/nextest/rewrite.rs
tools/xtask/src/stages/nextest/switched.rs
```

`tools/xtask/src/known/configured.rs` beside `tools/xtask/src/known/configured/`
is the same move. A folder that only gathers modules uses `mod.rs`, as
`tools/xtask/src/stages/dependencies/mod.rs` does.

When a folder reaches 15 modules, the next part goes into a module's own
folder in the same way, never into a folder of leftovers.

Do not move existing tests to make room. A test moved to another file is
removed from its old file, and `TEST-016` reports it
(`tools/xtask/src/known/weakened.rs` says how a test is matched).

## A file over its size on `main`

`known.toml` lists a file that is over its size, with its size and the
reason. Such a row only shrinks. Do not add one to pass: `KNOWN-001` reports
an added row or a raised `size` until a commit's trailer names it. Split the
file instead.

## What never to do

- Never name a module for its size or its kind (a folder of leftovers). A
  module is named for the one thing it holds, in the hub's words; a crate is
  never `common` (`crates/AGENTS.md`).
- Never put two unrelated things in one module because both are small.
