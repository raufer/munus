<!-- begin generated line -->
The embedded store: the store's port kept in SQLite, the one crate that reaches it.
<!-- end generated line -->
The crate `store-embedded`, an adapter of the plane: it imports `store` and `kernel`, and SQLite's binding, which enters through it alone (MAP-006).

## Rules

- **In memory, a store is one `memdb` database, held by a keeper connection; on a file, `File::new` alone sets the write-ahead log,** as `src/memory.rs` and `src/file.rs` say why. Held by `tests/store-embedded/`.
- **Every connection on a file has its journal, synchronisation and busy timeout read back exactly, or is refused,** because no kill shows a commit answered before its flush (on macOS, to the drive's cache). Held by `src/file/tests.rs`.
- **Each handle is a connection; in memory a store lacks durability, failover and a backup, on a file the last two.** Held by the suite's groups and `src/kills.rs`.
- **A call runs at its first poll on the caller's thread, boxes nothing and has no thread of its own,** so a host calls it where blocking is allowed.
- **A commit holds its numbers below 2^63, then is one `BEGIN IMMEDIATE` in the port's order, writing only on a landing; the operator answers `not_built`.** Held by the suite and `tests/store-embedded/calls.rs`.
- **A keep is one transaction, the value and the due time it moves; each other call that takes no revision is one statement, and a count adds in it.** Held by the suite and `src/courier/tests.rs`.
- **A fact's one due time is its column `due`: a step writes it, a signal moves only one that stands, and both reads use the seventh migration's index,** as `src/courier.rs` says. Held by the suite and `src/courier/tests.rs`.
- **A read by overlap answers as `seats::region::overlaps`, by index searches and never a scan,** as `src/cover.rs` says. Held by the suite and `src/cover/tests.rs`.
- **A migration that landed never changes, none after the third drops, and a file at another version is refused,** because a file keeps what it made. Held by `src/schema.rs`.
- **Keys keep the form `src/keys.rs` writes; the time is the clock's, never back of the latest the database keeps.** Held by their tests.

## Commands

```sh
cargo nextest run -p munus-store-embedded   # every test, the 60 kills among them
MUNUS_STORE_KILLS=20000 cargo nextest run -p munus-store-embedded -E 'test(=kills::the_kill_harness_holds_on_a_file)'   # the long run, by hand
cargo test --doc -p munus-store-embedded    # the examples
```

## Pointers

- [The store's port](../../ports/store/AGENTS.md) and [the storage suite](../../ports/store-suite/AGENTS.md)
