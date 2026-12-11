<!-- begin generated line -->
The program `munus`: it composes the command tree with the process's line, variables and clock, and holds no logic.
<!-- end generated line -->
A crate of the row `hosts`. It imports `cli` and what serves a start: the machine, `api-http`, the embedded store and anchor, tokio; in its tests `wire`, the client, the kit.

## Rules

- **`src/main.rs` calls `cli::main` with the process's arguments, its variables, `cli::SystemClock` and `serve::Composed`, and nothing else,** so that the program is the command tree and holds no rule of its own; `src/serve.rs` composes a server, deciding nothing.
- **Its tests hold the process, which the census does not:** the exit status, the streams, the readable form, colour off a terminal, a closed pipe (exit `1` and a note), a hostile line's time and size. Each case of `tests/munus/main.rs` keeps, in each form, snapshots of its streams and exit class (`.exit`) in `tests/munus/snapshots/`; `tests/munus/serve.rs` and `serve/` run the program as a server, keep its start lines, and hold the token of starts that race or are killed.
- **A snapshot is written again only on purpose,** with `SNAPSHOTS=overwrite`, after its change has been read; `verify` never writes one.
- **The kit's journeys run against the program's own crates,** in process through `tests/munus/journeys/driver.rs`: the machine over the embedded store in memory, behind the storage suite's `Faults`, every answer the machine's; a restart, a second machine over the same store and anchor. The kit's line, `snapshots/kit.line.txt` and `.json`, runs them alone and through `driver/paired.rs`, failing where the answers differ, and is held both ways with the floors read from `spec/`, the first rung's part counted over `spec/vectors`, so a change to a floor's file changes the line.

## Commands

```sh
cargo nextest run -p munus                       # the program's snapshots, streams and exit
SNAPSHOTS=overwrite cargo nextest run -p munus   # writes the snapshots again from the program, and the kit's line from its runs
cargo nextest run -p munus journeys              # the kit's journeys and its line, which a change to a floor or to the vectors' count rewrites with `SNAPSHOTS=overwrite`
```

## Pointers

- [`../../cli/AGENTS.md`](../../cli/AGENTS.md), the contract and its census, and the kit's words
