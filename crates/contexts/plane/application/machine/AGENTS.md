<!-- begin generated line -->
The machine: what composes the kernel with a store, and how it spells what the store holds.
<!-- end generated line -->
The crate `machine`, the plane's first of `application`: it imports `kernel` and `store` of the workspace, and `serde_json`.

## Rules

- **The machine decides nothing:** what an entry, a fact and a fact's keys are is the kernel's, so that one rule has one home. `machine::spell::fact` passes the keys it is given and makes none; nothing in this crate yet holds that they came from `kernel::ledger::keys::of`, since `kernel::shape::ledger::Keys` can be built by anyone.
- **An entry and a fact are written in a numbered spelling of the machine's own that names every field and every case of the kernel's type, with no `..`,** so that a field the kernel gains stops the build until the spelling says what becomes of it, and is never dropped in silence. Held by the build and by `tests/machine/spell.rs`, which reads back each spelled kind in each case.
- **One value has one spelling, and spelling 1 does not change under its number,** so that the bytes a store holds read back the same in every build. Held by `tests/machine/spell.rs` against `tests/machine/spell/spelling-1.txt`.
- **A fact of a kind the machine does not spell is refused by its kind,** so that whoever spells one stops as not built and writes nothing. Held by `tests/machine/spell.rs`.

## Language

Owns:

- **spelling**: the machine's own way of writing an entry or a fact as the bytes a store holds, numbered `machine::spell::SPELLING`; never the wire's, which is published.
- **spelled**: of a fact's kind, that the machine writes it: a role, a hold, a message and a task.

Reads from below: entry, fact, id, keys, as the kernel and the store's port name them.

## Commands

```sh
cargo nextest run -p munus-machine                           # each spelling, read back
cargo clippy -p munus-machine --all-targets -- -D warnings   # the workspace's lints
```

## Pointers

- [The kernel specification](../../../../../docs/spec/kernel.md), §1.1 and §1.2
