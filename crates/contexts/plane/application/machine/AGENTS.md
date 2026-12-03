<!-- begin generated line -->
The machine: what composes the kernel with a store, and the forms it keeps their values in.
<!-- end generated line -->
The crate `machine`, the plane's first of `application`: it imports `kernel` and `store` of the workspace, and `serde_json`.

## Rules

- **The machine decides nothing:** what an entry, a fact and a fact's keys are is the kernel's, so that one rule has one home. Held by the signature of `machine::spell::fact`, which takes the keys it writes.
- **An entry and a fact are kept in a numbered form of the machine's own that names every field and every case of the kernel's type, with no `..`,** so that a field the kernel gains stops the build until the form says what becomes of it, and is never dropped in silence. Held by the build and by `tests/machine/spell.rs`, which reads back each kept kind in each case.
- **A fact of a kind the machine does not keep is refused by its kind,** so that whoever spells one stops as not built and writes nothing. Held by `tests/machine/spell.rs`.

## Language

Owns:

- **form**: the machine's own spelling of an entry or a fact as the store keeps its bytes, numbered `machine::spell::FORM`; never the wire's, which is published.
- **kept**: of a fact's kind, that the machine writes it: a role, a hold, a message and a task.

Reads from below: entry, fact, id, keys, as the kernel and the store's port name them.

## Commands

```sh
cargo nextest run -p munus-machine                           # the kept forms, read back
cargo clippy -p munus-machine --all-targets -- -D warnings   # the workspace's lints
```

## Pointers

- [The kernel specification](../../../../../docs/spec/kernel.md), §1.1 and §1.2
