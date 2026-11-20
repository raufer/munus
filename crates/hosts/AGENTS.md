<!-- begin generated line -->
Programs. They compose, and hold no logic.
<!-- end generated line -->
The row `hosts`, at the top: a host may import every row below it, and nothing imports a host.

## Rules

- **A host composes and holds no logic,** so that every rule is tested in the crate that owns it: it hands the process's line, variables and clock to the crates below, and returns what they return.
- **Only a host reads the process's arguments and variables and chooses the clock,** and passes each down as a value, so that a test of a crate below gives its own. The two streams are the one writer's, in `cli`.
- **A host's tests run the built program as a reader meets it,** its streams and exit class against snapshots, and test no rule a crate below already holds.

## Map

<!-- begin generated map -->
- [`munus/`](munus/AGENTS.md): the program `munus`: it composes the command tree with the process's line, variables and clock, and holds no logic.
<!-- end generated map -->

## Commands

```sh
cargo build -p munus      # the program, at <target>/debug/munus
```

## Pointers

- [`../cli/AGENTS.md`](../cli/AGENTS.md), the contract the program speaks
