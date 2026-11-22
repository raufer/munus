<!-- begin generated line -->
The driven side: one adapter for each supplier.
<!-- end generated line -->
The layer `infrastructure` of the plane: each crate imports `ports`, `domain` and `utils`, and its one supplier.

## Map

<!-- begin generated map -->
- [`store-embedded/`](store-embedded/AGENTS.md): the embedded store: the store's port kept in SQLite, the one crate that reaches it.
- [`store-postgres/`](store-postgres/AGENTS.md): the store on Postgres: the store's port kept in a schema of a database it is given, the one crate that reaches Postgres.
<!-- end generated map -->
