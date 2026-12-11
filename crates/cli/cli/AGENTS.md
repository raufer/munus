<!-- begin generated line -->
The command tree that speaks the wire: its leaves, the reading of a line, the one renderer and the one writer.
<!-- end generated line -->
A crate of the row `cli`. It imports `wire` alone of the workspace, and never a context; its words are the `### cli` block of `../AGENTS.md`.

## Rules

- **A leaf is a `Command` in `tree()`: its `wire::Leaf`, how its positional words resolve, how it runs, and a line it states will refuse for each reason it lists but `SHARED_REASONS` (`Command::refusing`),** so that the census reads every leaf from one list. A leaf returns its outcome with the `args` it was given, and never prints.
- **A leaf runs on a thread of its own while a `Clock` waits for it,** so that a test reaches a limit without waiting: `SystemClock` in the program, a clock whose limit has passed in the census.
- **What a start of `serve` asks of the file system is one value, `serve::Files`,** so that a test answers one call as another user's directory, a full volume or one with no hard links would (`tests/cli/serve/files.rs`): `SystemFiles` in the program.
- **`run` is the outermost writer, and the only maker of `internal_error`:** a fault of the program, an `Error`, prints that refusal with its retry and exits `1`, the fault's own text in one note on standard error. A refusal is never an `Error`.
- **The bounds are `bound`'s, one home:** `WORDS`, 64 words; `ARGUMENT` and `ECHO`, 128 characters; `DIRECTORY`, 4,096; `REFUSAL`, 4,096 bytes.
- **`src/words.rs` is written by the example `words`, a generator to `cargo xtask gen`'s contract (`--check` writes nothing; no `--base`), and `tests/cli/spec.rs` reads the table for it and for the test,** so that the two read it alike. Built outside the repository, the crate needs no specification; its test of the words then fails, naming where it looked.
- **The census's validator, `jsonschema`, is a test's dependency alone, pinned exactly,** so that no program ships it.

## Commands

```sh
cargo nextest run -p munus-cli                  # unit tests, the census, its planted leaves, the words, the time limit
cargo test --doc -p munus-cli                   # every public item's example
cargo run -p munus-cli --example words          # rewrites src/words.rs from the specification's table of words
cargo run -p munus-cli --example words -- --check   # names src/words.rs when it is stale, and writes nothing
```

## Pointers

- [`../AGENTS.md`](../AGENTS.md), the contract and the census
- [`tests/cli/census/checks.rs`](tests/cli/census/checks.rs), each check of the census
