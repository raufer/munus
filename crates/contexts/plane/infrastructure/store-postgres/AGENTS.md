<!-- begin generated line -->
The store on Postgres: the store's port kept in a schema of a database it is given, the one crate that reaches Postgres.
<!-- end generated line -->
The crate `store-postgres`, an adapter of the plane: it imports `store`, `kernel` and Postgres's driver, which enters through it alone (MAP-006).

## Rules

- **The store is kept in a schema it is given, and makes only its tables there,** never a schema, role or extension; `Schema::new` takes an empty one, under `version`'s lock. Held by `tests/store-postgres/opening.rs`.
- **Every connection reads back the server's version and durability settings, or is refused,** since no test shows a lost flush. Held by `src/unopened/tests.rs` and `opening.rs`.
- **Only the driver's typed calls on the unnamed statement, and `batch_execute` for fixed text, reach the server,** so a transaction pooler may stand in front; no session lock, no `LISTEN`. Held by `disallowed-methods` in `clippy.toml`.
- **A commit holds its numbers below 2^63, then two flights of one `READ COMMITTED` transaction: the head moved from the one expected, the era read after it, the guards `FOR SHARE`;** a dropped call or killed client leaves nothing half-written. Held by the suite, `writers.rs` and `src/kills.rs`.
- **It builds every group, lacking failover alone, but what a step carries, refused, not dropped; the due list and feed search an index,** costing what they find. Held by the suite, `carried.rs` and the plans of `src/courier/`, `src/followers/`.
- **A backup is the export's records under `munus postgres backup`, of one snapshot; a restore takes the head's fence first, the trigger off only inside it,** so only the tables' owner restores. Held by `tests/store-postgres/operating.rs`.
- **A landed migration never changes and none drops; keys are `bytea`, in `store::kept`'s form.** Held by `src/migration.rs` and `beside.rs`.

## Commands

```sh
MUNUS_TEST_POSTGRES_URL=postgresql://USER@127.0.0.1:5432/DB cargo nextest run -p munus-store-postgres   # your own Postgres
MUNUS_STORE_KILLS=600 cargo nextest run -p munus-store-postgres -E 'test(=kills::the_kill_harness_holds_on_postgres)'   # the long run
cargo xtask verify   # starts a throwaway Postgres
```

## Pointers

- [The store's port](../../ports/store/AGENTS.md) and [the storage suite](../../ports/store-suite/AGENTS.md)
