<!-- begin generated line -->
The embedded store: the store's port kept in SQLite, the one crate that reaches it.
<!-- end generated line -->
The crate `store-embedded`, an adapter of the plane: it imports `store` and `kernel`, and SQLite's binding, which enters through it alone (MAP-006).

## Rules

- **In memory, a store is one named database of SQLite's `memdb`, never the shared cache, and its place holds a keeper connection for its life,** because the database goes with its last connection and the shared cache refuses a second writer. Held by `tests/store-embedded/memory.rs`.
- **Each handle is a connection of its own, so the store serves several writers; in memory it lacks durability, failover and a backup,** because nothing of it outlives its process. Held by `tests/store-embedded/groups.rs`.
- **A call runs its statements at its first poll, on the caller's thread, boxes nothing and names no runtime,** so a host calls it where blocking is allowed. Held by the port's signatures.
- **A commit holds its numbers below 2^63, then is one `BEGIN IMMEDIATE` that checks in the port's order and writes nothing but on a landing; what is not built answers `not_built`,** so that a refused step leaves no trace. Held by the storage suite and `tests/store-embedded/calls.rs`.
- **What takes no revision is one statement a call, and a count adds in the statement that returns it,** so that writers at once lose none. Held by the storage suite.
- **The schema is the migrations of `src/schema.rs`, its version in `user_version`, and one on `main` never changes,** because a file keeps what it made.
- **A key is kept in the form `src/keys.rs` writes, each held to a literal,** so that a change of the form is seen as one. Held by its tests.
- **The time is the clock the store is given, held never to run back,** so that a test's clock is a value; the tests' clock runs back on every read.

## Commands

```sh
cargo nextest run -p munus-store-embedded   # the suite's two groups, the opening, the time, the calls, what is kept, the keys
cargo test --doc -p munus-store-embedded    # the examples
```

## Pointers

- [The store's port](../../ports/store/AGENTS.md), its groups and words
- [The storage suite](../../ports/store-suite/AGENTS.md)
