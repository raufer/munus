<!-- begin generated line -->
The machine: what admits an act and makes a read through a store, deciding nothing, and how
<!-- end generated line -->
The crate `machine`, the plane's first of `application`: it imports `kernel` and `store` of the workspace, and `serde_json`; its tests alone the embedded store and the storage suite.

## Rules

- **The machine decides nothing:** what an entry, a fact and a fact's keys are is the kernel's, so that one rule has one home. The verdict it commits is the kernel's, and the step gives each fact the keys `kernel::ledger::keys::of` makes and no other (`src/admit/step.rs`); `machine::spell::fact` passes the keys it is given. Held by `tests/machine/journey.rs`, whose repeats are refused only while the keys the store counts by are the kernel's.
- **Every read of one conversation is made at one head:** the first read pins it, a read at another starts the conversation again from an empty table, and a commit that finds the head moved decides again, so that no step and no read rests on answers read at two heads. Held by `tests/machine/admit.rs`.
- **A question the machine has not built is left unanswered, and a round of only such stops the act as not built, naming them;** so does a fact it does not spell, a verdict that carries a budget or a turn, and a chain in a capacity named. A stop writes nothing and makes no id. Held by `tests/machine/admit.rs`.
- **A machine serves one space:** an act made in another is the machine's fault, before anything is read or written, so that no act lands in a ledger it was not made for. Held by `tests/machine/admit.rs`.
- **The anchor moves past each id a decision made, and past the step's last revision, before the commit,** so that an id is never made twice, whether or not a commit whose answer was lost landed. Held by `tests/machine/admit.rs`.
- **An answer given by construction holds only while no act the machine takes makes its state:** `Revoked` and `Offered` are `false`, `Door`, `OpenTurn` and `Turn` none, `Shown` empty. An act that makes an offer stops at its spelling (`tests/machine/admit.rs`); one that makes a turn stops at the step; no act of the kernel revokes a principal or opens a door.
- **The machine answers an act only once the store answers its commit,** which a store does only once the step is durable (§8.1, step 6); a commit whose answer is lost is answered unsure. A store with no failover gives no more than that.
- **An entry and a fact are written in a numbered spelling of the machine's own that names every field and every case of the kernel's type, with no `..`,** so that a field the kernel gains stops the build until the spelling says what becomes of it, and is never dropped in silence. Held by the build and by `tests/machine/spell.rs`, which reads back each spelled kind in each case.
- **One value has one spelling, and spelling 1 does not change under its number,** so that the bytes a store holds read back the same in every build. Held by `tests/machine/spell.rs` against `tests/machine/spell/spelling-1.txt`.
- **A fact of a kind the machine does not spell is refused by its kind,** so that whoever spells one stops as not built and writes nothing. Held by `tests/machine/spell.rs`.

## Language

Owns:

- **spelling**: the machine's own way of writing an entry or a fact as the bytes a store holds, numbered `machine::spell::SPELLING`; never the wire's, which is published.
- **spelled**: of a fact's kind, that the machine writes it: a role, a hold, a message and a task.
- **setting**: the space a machine serves, as a value given at its making: its name, its owner and the lines that stand.
- **standing**: of a line of §6.7, that it holds in the space; a line that does not stand is not named.
- **conversation**: the rounds of one decider over the store's reads at one head (`converse`), from an empty table; the kernel's word is a round.

Reads from below: entry, fact, id, keys, verdict, question, head, era, anchor, step, as the kernel and the store's port name them.

## Commands

```sh
cargo nextest run -p munus-machine                           # the journey, each branch, each spelling
cargo clippy -p munus-machine --all-targets -- -D warnings   # the workspace's lints
```

## Pointers

- [The kernel specification](../../../../../docs/spec/kernel.md), §1.1, §1.2, §8.1 and §8.3
