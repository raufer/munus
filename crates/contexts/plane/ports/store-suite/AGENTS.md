<!-- begin generated line -->
The storage suite: a function for each clause of what a store must give, which each store's tests run, and the wrapper that injects faults at the port's edge.
<!-- end generated line -->
The crate `store-suite`, the store port's suite: it imports `store` and `kernel` alone of the workspace, and only tests depend on it.

## Rules

- **A clause gives its result and never panics,** so that one assertion over a `munus_store_suite::Run` shows what broke. Held by `tests/store-suite/proof.rs`.
- **A clause whose capability a store lacks is not run, says so, and asks the store nothing,** so that a lack never reads as held. Held by the proofs.
- **The suite drives no future and starts no thread:** work at once goes through `munus_store_suite::Factory::apart`, so that each store runs the suite on its own runtime. Held by the proofs.
- **A clause makes its calls, then judges the answers in `src/judge.rs`,** so that each judgment is tested with no store. Held by `src/judge/tests.rs`.
- **The suite's own tests run on a store that has built nothing,** because there is no fake of the store. Held by `tests/store-suite/unbuilt.rs`.
- **The wrapper faults at two points of the commit or a pull's keep, and passes every other call, defaulted or not,** so that a test names where a fault falls. Held by `tests/store-suite/faults.rs`.
- **Durability is held by ending a child process inside its commits,** and two cases that must fail (`docs/store.md`). Held by `tests/store-suite/kills.rs`.
- **A store's tests run the suite under a limit of time, and with a clock that runs back,** because a call that never returns hangs its clause, and a clock that never runs back proves no guard (`docs/store.md`). Held by each store's tests.

## Commands

```sh
cargo nextest run -p munus-store-suite                           # the proof, the wrapper, the harness and the judgments
cargo test --doc -p munus-store-suite                            # the examples
cargo clippy -p munus-store-suite --all-targets -- -D warnings   # the workspace's lints
```

## Pointers

- [What a store must give](../../../../../docs/store.md), the contract the suite holds
- [The store's port](../store/AGENTS.md), its groups and words
- [The kernel specification](../../../../../docs/spec/kernel.md), §1.1, §1.3 and §9
