<!-- begin generated line -->
The kernel: the specification's nouns, and how the kernel is asked and what it asks back.
<!-- end generated line -->
The crate `kernel`, the plane's domain: what every other crate of the plane stands on.

## Rules

- **No dependency at all, in its tests either,** so that the kernel is the same wherever it runs. Held by MAP-004.
- **No `std`: the crate builds for `wasm32v1-none`,** with `core` and `alloc` alone, so that nothing reaches a machine through it. Held by the stage `wasm32v1-none` of `verify`; `rust-toolchain.toml` names the target, which that stage and `cargo xtask doctor` hold (PIN-001).
- **No clock, no randomness, nothing asynchronous:** the time is a value in each call, and the kernel keeps nothing between calls, so that given every answer it decides at once, the same each time.
- **A word enters the specification first:** each word of its table of words (§12) has exactly one type, named in `WORDS` of `src/shape/mod.rs` and nowhere else, and the kernel gives no type a word the table lacks. Held by `src/shape/tests.rs`, which reads the table from `docs/spec/kernel.md` with the repository's one reader of it, `cli`'s.
- **A position is a case of a closed sum that carries only its own fields, and a transition takes the case it leaves by value and names every field of it,** so that a field added later stops the build until each transition says what becomes of it. Held by `clippy::rest_pattern_accessible_field`, denied in `src/lib.rs`.
- **A position is read by a `match` that names every case, so that a case added later stops the build.** Held by `wildcard_enum_match_arm` and SUM-001, which refuses `if let … else`, `let … else` and `matches!` on the sums of positions.
- **Every decider is written in two halves, the reads it needs and then its checks, over a typed table of answers with one map for each kind of question** (`src/shape/ask.rs`), so that it names every read it can at once. Each act's test holds the questions of each round it takes, so that a read left out of the first half, which its checks still find a round later, is seen; `tests/kernel/form.rs` holds the mechanism and its one example, which decides nothing.
- **A clause lives in the folder named for the section that states it,** and `src/shape/` holds the nouns alone, each citing the section that defines it.

## Language

Its words are the specification's: §12 and each section define them, and the kernel translates none. Beside them, it owns:

- **decider**: a pure function of what happened, the time and the answers known so far, which returns its output or the questions it lacks.
- **question**: what a decider asks of the store, the seams or its caller, one of a closed sum of kinds.
- **round**: one call of a decider, and the questions it names.
- **verdict**: what a decider of an act returns: what fell due on the way, and the act's entry or its refusal.

## Commands

```sh
cargo nextest run -p munus-kernel                             # the words, the form and the rounds
cargo build -p munus-kernel --lib --target wasm32v1-none      # the build with no `std`, as `verify` runs it
cargo clippy -p munus-kernel --all-targets -- -D warnings     # the workspace's lints and the kernel's own
```

## Pointers

- [The kernel specification](../../../../../docs/spec/kernel.md), §12 for the words
