<!-- begin generated line -->
The program `munus`: it composes the command tree with the process's line, variables and clock, and holds no logic.
<!-- end generated line -->
A crate of the row `hosts`. It imports `cli`, and in its tests `wire`.

## Rules

- **`src/main.rs` calls `cli::main` with the process's arguments, its variables and `cli::SystemClock`, and nothing else,** so that the program is the command tree and holds no rule of its own.
- **Its tests hold the process, which the census does not:** the exit status as the system sees it, the streams, the readable form, colour off a terminal, a closed pipe (exit `1` and a note), and a hostile line's time and size. Each case of `tests/munus/main.rs` keeps, in each form, a snapshot of standard output, of standard error and of the exit class (`.exit`), in `tests/munus/snapshots/`.
- **A snapshot is written again only on purpose,** with `SNAPSHOTS=overwrite`, after its change has been read; `verify` never writes one.

## Commands

```sh
cargo nextest run -p munus                       # the program's snapshots, in both forms, its streams and its exit
SNAPSHOTS=overwrite cargo nextest run -p munus   # writes the snapshots again from the program
```

## Pointers

- [`../../cli/AGENTS.md`](../../cli/AGENTS.md), the contract and its census
