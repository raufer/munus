<!-- begin generated line -->
The store on Postgres: the store's port kept in a schema of a database it is given, the one crate that reaches Postgres.
<!-- end generated line -->
The crate `store-postgres`, an adapter of the plane: it imports `store` and `kernel`, and Postgres's driver, which enters through it alone (MAP-006), with Tokio for the driver's connections.

## Rules

- **The store is kept in a schema it is given and makes only its own tables there,** never a schema, database, role or extension; `Schema::new` takes a schema that holds nothing, under the lock of its table `version`. Held by `tests/store-postgres/opening.rs`.
- **Every connection reads back the server's version and the settings a commit's durability rests on, or is refused,** because no test of behaviour shows a commit answered before its flush. Held by `src/unopened/tests.rs` and `opening.rs`.
- **Only the driver's typed calls on the unnamed statement, and `batch_execute` for fixed text, reach the server,** so a transaction pooler may stand in front; no advisory or session lock, no `LISTEN`. Held by `disallowed-methods` in `clippy.toml`.
- **A commit holds its numbers below 2^63, then two flights of one `READ COMMITTED` transaction: the head moved from the one expected, the era read after it, the guards `FOR SHARE`.** Held by the suite and `writers.rs`.
- **A call dropped before its answer leaves no transaction open.** Held by `writers.rs`.
- **The store implements `store::Ledger` and `store::Beside` and no other group,** so the compiler holds what is not built. Held by the suite's groups.
- **A landed migration never changes and none drops; keys are `bytea`, in `store::kept`'s form.** Held by `src/migration.rs` and `beside.rs`.

## Commands

```sh
MUNUS_TEST_POSTGRES_URL=postgresql://USER@127.0.0.1:5432/DB cargo nextest run -p munus-store-postgres   # against a Postgres of your own
cargo xtask verify   # starts a throwaway Postgres with Docker for these tests
```

## Pointers

- [The store's port](../../ports/store/AGENTS.md) and [the storage suite](../../ports/store-suite/AGENTS.md)
