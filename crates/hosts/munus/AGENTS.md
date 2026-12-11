<!-- begin generated line -->
The program `munus`: it composes the command tree with the process's line, variables and clock, and holds no logic.
<!-- end generated line -->
A crate of the row `hosts`. It imports `cli`; in its tests `wire`, and the kit with the program's own crates.

## Rules

- **`src/main.rs` calls `cli::main` with the process's arguments, its variables and `cli::SystemClock`, and nothing else,** so that the program is the command tree and holds no rule of its own.
- **Its tests hold the process, which the census does not:** the exit status as the system sees it, the streams, the readable form, colour off a terminal, a closed pipe (exit `1` and a note), and a hostile line's time and size. Each case of `tests/munus/main.rs` keeps, in each form, a snapshot of standard output, of standard error and of the exit class (`.exit`), in `tests/munus/snapshots/`; `tests/munus/serve.rs` keeps a start on a kept directory, and each event of a server's log as `cli::log` writes it, and holds the token that starts racing on one directory, or killed, leave there.
- **A snapshot is written again only on purpose,** with `SNAPSHOTS=overwrite`, after its change has been read; `verify` never writes one.
- **The kit's journeys run against the program's own crates,** in process through `tests/munus/journeys/driver.rs`: the machine over the embedded store in memory, behind the storage suite's `Faults`, every answer the machine's; a restart, a second machine over the same store and anchor. The kit's line, `snapshots/kit.line.txt` and `.json`, runs them through `driver/paired.rs`, failing where the wire and in process differ, and is held both ways with the floors read from `spec/`, the first rung's part counted over `spec/vectors`, so a change to a floor's file changes the line.

## Commands

```sh
cargo nextest run -p munus                       # the program's snapshots, in both forms, its streams and its exit
SNAPSHOTS=overwrite cargo nextest run -p munus   # writes the snapshots again from the program, and the kit's line from its runs
cargo nextest run -p munus journeys              # the kit's journeys and its line, which a change to a floor or to the vectors' count rewrites with `SNAPSHOTS=overwrite`
```

## Pointers

- [`../../cli/AGENTS.md`](../../cli/AGENTS.md), the contract and its census, and the kit's words
